use std::{
    mem::transmute,
    num::{NonZeroU8, NonZeroUsize},
};

use anyhow::{Result, anyhow};
use vapoursynth::frame::Frame;

use crate::{
    dct::DctHelper,
    fake::group_of_planes::FakeGroupOfPlanes,
    mv::{MV_SIZE, MotionVector},
    mv_gof::MVGroupOfFrames,
    params::{DctMode, DivideMode, MotionFlags, PenaltyScaling, SearchType, Subpel},
    plane_of_blocks::{MvsOutput, PlaneOfBlocks},
    util::{Pixel, get_dbg, get_dbg_mut, median},
};

#[allow(dead_code)]
pub struct GroupOfPlanes<T: Pixel> {
    pub blk_size_x: NonZeroUsize,
    pub blk_size_y: NonZeroUsize,
    pub level_count: usize,
    pub overlap_x: usize,
    pub overlap_y: usize,
    pub x_ratio_uv: NonZeroU8,
    pub y_ratio_uv: NonZeroU8,
    pub divide_extra: DivideMode,
    planes: Vec<PlaneOfBlocks<T>>,
}

impl<T: Pixel> GroupOfPlanes<T> {
    pub fn new(
        blk_size_x: NonZeroUsize,
        blk_size_y: NonZeroUsize,
        level_count: usize,
        pel: Subpel,
        motion_flags: MotionFlags,
        overlap_x: usize,
        overlap_y: usize,
        blk_x: NonZeroUsize,
        blk_y: NonZeroUsize,
        x_ratio_uv: NonZeroU8,
        y_ratio_uv: NonZeroU8,
        divide_extra: DivideMode,
        bits_per_sample: NonZeroU8,
    ) -> Result<Self> {
        let mut planes = Vec::with_capacity(level_count);

        let mut pel_current = pel;
        let mut motion_flags_current = motion_flags;
        let width_b = NonZeroUsize::new((blk_size_x.get() - overlap_x) * blk_x.get() + overlap_x)
            .ok_or_else(|| anyhow!("invalid width calculation"))?;
        let height_b = NonZeroUsize::new((blk_size_y.get() - overlap_y) * blk_y.get() + overlap_y)
            .ok_or_else(|| anyhow!("invalid height calculation"))?;

        for i in 0..level_count {
            if i == level_count - 1 {
                motion_flags_current |= MotionFlags::SMALLEST_PLANE;
            }

            let blk_x_current = NonZeroUsize::new(
                ((width_b.get() >> i) - overlap_x) / (blk_size_x.get() - overlap_x),
            )
            .ok_or_else(|| anyhow!("invalid block x calculation"))?;
            let blk_y_current = NonZeroUsize::new(
                ((height_b.get() >> i) - overlap_y) / (blk_size_y.get() - overlap_y),
            )
            .ok_or_else(|| anyhow!("invalid block y calculation"))?;

            planes.push(PlaneOfBlocks::new(
                blk_x_current,
                blk_y_current,
                blk_size_x,
                blk_size_y,
                pel_current,
                i,
                motion_flags_current,
                overlap_x,
                overlap_y,
                x_ratio_uv,
                y_ratio_uv,
                bits_per_sample,
            ));
            pel_current = Subpel::Full;
        }

        Ok(Self {
            blk_size_x,
            blk_size_y,
            level_count,
            overlap_x,
            overlap_y,
            x_ratio_uv,
            y_ratio_uv,
            divide_extra,
            planes,
        })
    }

    pub fn search_mvs(
        &mut self,
        src_gof: &MVGroupOfFrames,
        src_frame_data: &Frame,
        ref_gof: &MVGroupOfFrames,
        ref_frame_data: &Frame,
        search_type: SearchType,
        search_type_coarse: SearchType,
        search_param: i32,
        pel_search: i32,
        lambda: u32,
        lambda_sad: u32,
        penalty_new: u16,
        penalty_level: PenaltyScaling,
        global: bool,
        field_shift: i32,
        dct_mode: DctMode,
        penalty_zero: u16,
        mut penalty_global: u16,
        bad_sad: u64,
        bad_range: i32,
        meander: bool,
        try_many: bool,
    ) -> Result<MvsOutput> {
        #[cfg(feature = "tracing")]
        let _search_span = tracing::info_span!(
            "zoomv.group.search_mvs",
            levels = self.level_count,
            blk_size_x = self.blk_size_x.get(),
            blk_size_y = self.blk_size_y.get(),
            search = ?search_type,
            coarse_search = ?search_type_coarse,
        )
        .entered();

        let mut out_idx = 0;
        let size = self.get_array_size();
        let mut vectors = MvsOutput {
            validity: true,
            block_data: vec![0; size].into_boxed_slice(),
        };
        // write group size
        get_dbg_mut(
            get_dbg_mut(&mut vectors.block_data, out_idx..),
            ..size_of::<i32>(),
        )
        .copy_from_slice(&(size as i32).to_le_bytes());
        out_idx += size_of::<i32>();
        // write validity
        let validity = vectors.validity;
        get_dbg_mut(
            get_dbg_mut(&mut vectors.block_data, out_idx..),
            ..size_of::<i32>(),
        )
        .copy_from_slice(&(validity as i32).to_le_bytes());
        out_idx += size_of::<i32>();

        let field_shift_cur = if self.level_count - 1 == 0 {
            field_shift
        } else {
            0
        };

        let mut global_mv = MotionVector::zero();
        if !global {
            penalty_global = penalty_zero;
        }

        // Search the motion vectors, for the low details interpolations first
        let mut mean_luma_change = 0;
        let search_type_smallest = if self.level_count == 1
            || [SearchType::Horizontal, SearchType::Vertical].contains(&search_type)
        {
            search_type
        } else {
            search_type_coarse
        };
        let search_param_smallest = if self.level_count == 1 {
            pel_search
        } else {
            search_param
        };
        let try_many_level = try_many && self.level_count > 1;
        {
            #[cfg(feature = "tracing")]
            let _coarsest_span = tracing::info_span!(
                "zoomv.group.search_mvs.level",
                level = self.level_count - 1,
                search = ?search_type_smallest,
                param = search_param_smallest,
            )
            .entered();

            get_dbg_mut(&mut self.planes, self.level_count - 1).search_mvs(
                out_idx,
                get_dbg(&src_gof.frames, self.level_count - 1),
                src_frame_data,
                get_dbg(&ref_gof.frames, self.level_count - 1),
                ref_frame_data,
                search_type_smallest,
                search_param_smallest,
                lambda,
                lambda_sad,
                penalty_new,
                penalty_level,
                &mut vectors,
                &mut global_mv,
                field_shift_cur,
                dct_mode,
                &mut mean_luma_change,
                penalty_zero,
                penalty_global,
                bad_sad,
                bad_range,
                meander,
                try_many_level,
            )?;
        }
        out_idx += get_dbg(&self.planes, self.level_count - 1)
            .get_array_size(self.divide_extra)
            .get();

        // Refining the search until we reach the highest detail interpolation.
        for i in (0..=(self.level_count - 2)).rev() {
            // full search for coarse planes
            let search_type_level = if i == 0
                || search_type == SearchType::Horizontal
                || search_type == SearchType::Vertical
            {
                search_type
            } else {
                search_type_coarse
            };
            // special case for finest level
            let search_param_level = if i == 0 { pel_search } else { search_param };

            // Use split_at_mut to avoid borrowing conflicts
            let (planes_left, planes_right) = self.planes.split_at_mut(i + 1);
            let plane_i = get_dbg_mut(planes_left, i);
            let plane_i_plus_1 = get_dbg_mut(planes_right, 0);

            if global {
                // get updated global MV (doubled)
                plane_i_plus_1.estimate_global_mv_doubled(&mut global_mv);
            }
            plane_i.interpolate_prediction(plane_i_plus_1);
            // may be non zero for finest level only
            let field_shift_cur = if i == 0 { field_shift } else { 0 };
            // not for finest level to not decrease speed
            let try_many_level = try_many && i > 0;

            #[cfg(feature = "tracing")]
            let _level_span = tracing::info_span!(
                "zoomv.group.search_mvs.level",
                level = i,
                search = ?search_type_level,
                param = search_param_level,
            )
            .entered();

            plane_i.search_mvs(
                out_idx,
                get_dbg(&src_gof.frames, i),
                src_frame_data,
                get_dbg(&ref_gof.frames, i),
                ref_frame_data,
                search_type_level,
                search_param_level,
                lambda,
                lambda_sad,
                penalty_new,
                penalty_level,
                &mut vectors,
                &mut global_mv,
                field_shift_cur,
                dct_mode,
                &mut mean_luma_change,
                penalty_zero,
                penalty_global,
                bad_sad,
                bad_range,
                meander,
                try_many_level,
            )?;
            out_idx += get_dbg(&self.planes, i)
                .get_array_size(self.divide_extra)
                .get();
        }

        Ok(vectors)
    }

    pub(crate) fn recalculate_mvs(
        &mut self,
        fake_gop: &FakeGroupOfPlanes,
        src_gof: &MVGroupOfFrames,
        src_frame_data: &Frame,
        ref_gof: &MVGroupOfFrames,
        ref_frame_data: &Frame,
        search_type: SearchType,
        search_param: i32,
        lambda: u32,
        penalty_new: u16,
        field_shift: i32,
        th_sad: u64,
        dct_helper: Option<DctHelper>,
        dct_mode: DctMode,
        smooth: bool,
        meander: bool,
    ) -> Result<MvsOutput> {
        #[cfg(feature = "tracing")]
        let _search_span = tracing::info_span!(
            "zoomv.group.recalculate_mvs",
            blk_size_x = self.blk_size_x.get(),
            blk_size_y = self.blk_size_y.get(),
            search = ?search_type,
            param = search_param,
        )
        .entered();

        let mut out_idx = 0;
        let size = self.get_array_size();
        let mut vectors = MvsOutput {
            validity: true,
            block_data: vec![0; size].into_boxed_slice(),
        };
        // write group size
        get_dbg_mut(
            get_dbg_mut(&mut vectors.block_data, out_idx..),
            ..size_of::<i32>(),
        )
        .copy_from_slice(&(size as i32).to_le_bytes());
        out_idx += size_of::<i32>();
        // write validity
        let validity = vectors.validity;
        get_dbg_mut(
            get_dbg_mut(&mut vectors.block_data, out_idx..),
            ..size_of::<i32>(),
        )
        .copy_from_slice(&(validity as i32).to_le_bytes());
        out_idx += size_of::<i32>();

        // Search the motion vectors, for the low details interpolations first
        // Refining the search until we reach the highest detail interpolation.
        #[cfg(feature = "tracing")]
        let _level_span =
            tracing::info_span!("zoomv.group.recalculate_mvs.level", level = 0).entered();

        get_dbg_mut(&mut self.planes, 0).recalculate_mvs(
            out_idx,
            fake_gop,
            get_dbg(&src_gof.frames, 0),
            src_frame_data,
            get_dbg(&ref_gof.frames, 0),
            ref_frame_data,
            search_type,
            search_param,
            lambda,
            penalty_new,
            &mut vectors,
            field_shift,
            th_sad,
            dct_helper,
            dct_mode,
            smooth,
            meander,
        )?;
        Ok(vectors)
    }

    pub fn extra_divide(&self, out: &mut MvsOutput) {
        let mut start_idx = 2 * size_of::<i32>();
        // skip all levels up to finest estimated
        for i in (1..self.level_count).rev() {
            start_idx += get_dbg(&self.planes, i)
                .get_array_size(DivideMode::None)
                .get();
        }

        let size = i32::from_le_bytes(
            get_dbg(get_dbg(&out.block_data, start_idx..), ..size_of::<i32>())
                .try_into()
                .expect("slice with incorrect length"),
        ) as usize;
        let blk_y = get_dbg(&self.planes, 0).blk_y.get();
        let blk_x = get_dbg(&self.planes, 0).blk_x.get();
        // finest estimated plane
        let mut in_idx = start_idx + size_of::<u32>();
        // position for divided subblocks data
        let mut out_idx = start_idx + size + size_of::<u32>();

        // top blocks
        for bx in 0..blk_x {
            extra_divide_block_data(out, in_idx, out_idx, bx, blk_x);
        }

        out_idx += blk_x * 4 * MV_SIZE;
        in_idx += blk_x * MV_SIZE;

        // middle blocks
        for _by in 1..(blk_y - 1) {
            let bx = 0;
            extra_divide_block_data(out, in_idx, out_idx, bx, blk_x);

            for bx in 1..(blk_x - 1) {
                extra_divide_block_data(out, in_idx, out_idx, bx, blk_x);

                if self.divide_extra == DivideMode::Median {
                    assign_median(
                        out,
                        in_idx,
                        out_idx,
                        bx,
                        bx - 1,
                        bx as isize - blk_x as isize,
                        bx * 2,
                    );
                    assign_median(
                        out,
                        in_idx,
                        out_idx,
                        bx,
                        bx + 1,
                        bx as isize - blk_x as isize,
                        bx * 2 + 1,
                    );
                    assign_median(
                        out,
                        in_idx,
                        out_idx,
                        bx,
                        bx - 1,
                        (bx + blk_x) as isize,
                        bx * 2 + blk_x * 2,
                    );
                    assign_median(
                        out,
                        in_idx,
                        out_idx,
                        bx,
                        bx + 1,
                        (bx + blk_x) as isize,
                        bx * 2 + blk_x * 2 + 1,
                    );
                }
            }

            let bx = blk_x - 1;
            extra_divide_block_data(out, in_idx, out_idx, bx, blk_x);

            out_idx += blk_x * 4 * MV_SIZE;
            in_idx += blk_x * MV_SIZE;
        }

        // bottom blocks
        for bx in 0..blk_x {
            extra_divide_block_data(out, in_idx, out_idx, bx, blk_x);
        }
    }

    #[must_use]
    fn get_array_size(&self) -> usize {
        let mut size = 2 * size_of::<u32>();
        for i in 0..self.level_count {
            size += get_dbg(&self.planes, i)
                .get_array_size(self.divide_extra)
                .get();
        }
        size
    }

    #[must_use]
    pub(crate) fn write_default_to_array(&self) -> MvsOutput {
        let array_size = self.get_array_size();
        let mut vectors = MvsOutput {
            validity: false,
            block_data: vec![0; array_size].into_boxed_slice(),
        };

        // Store the size as i32 for compatibility with C plugin
        let i32_size = size_of::<i32>();
        get_dbg_mut(&mut vectors.block_data, ..i32_size)
            .copy_from_slice(&(array_size as i32).to_le_bytes());

        // Store the validity as i32 for compatibility with C plugin
        get_dbg_mut(get_dbg_mut(&mut vectors.block_data, i32_size..), ..i32_size)
            .copy_from_slice(&(vectors.validity as i32).to_le_bytes());

        let mut start = i32_size * 2;
        for i in (0..self.level_count).rev() {
            let plane_array = get_dbg(&self.planes, i).write_default_to_array(self.divide_extra);
            get_dbg_mut(
                get_dbg_mut(&mut vectors.block_data, start..),
                ..plane_array.len(),
            )
            .copy_from_slice(&plane_array);
            start += plane_array.len();
        }
        vectors
    }
}

#[warn(clippy::indexing_slicing, reason = "hot function, use get_dbg")]
fn extra_divide_block_data(
    out: &mut MvsOutput,
    in_idx: usize,
    out_idx: usize,
    bx: usize,
    blk_x: usize,
) {
    // SAFETY: Size is checked
    let mut block: MotionVector = unsafe {
        transmute::<[u8; MV_SIZE], _>(
            get_dbg(get_dbg(&out.block_data, in_idx + bx * MV_SIZE..), ..MV_SIZE)
                .try_into()
                .expect("slice with incorrect length"),
        )
    };
    block.sad >>= 2;

    let block_bytes = block.bytes();
    let data = get_dbg_mut(&mut out.block_data, out_idx..);
    // top left subblock
    get_dbg_mut(get_dbg_mut(data, bx * 2 * MV_SIZE..), ..MV_SIZE).copy_from_slice(block_bytes);
    // top right subblock
    get_dbg_mut(get_dbg_mut(data, (bx * 2 + 1) * MV_SIZE..), ..MV_SIZE)
        .copy_from_slice(block_bytes);
    // bottom left subblock
    get_dbg_mut(
        get_dbg_mut(data, (bx * 2 + blk_x * 2) * MV_SIZE..),
        ..MV_SIZE,
    )
    .copy_from_slice(block_bytes);
    // bottom right subblock
    get_dbg_mut(
        get_dbg_mut(data, (bx * 2 + blk_x * 2 + 1) * MV_SIZE..),
        ..MV_SIZE,
    )
    .copy_from_slice(block_bytes);
}

#[warn(clippy::indexing_slicing, reason = "hot function, use get_dbg")]
fn get_median(v: &mut MotionVector, v1: MotionVector, v2: MotionVector, v3: MotionVector) {
    v.x = median(v1.x, v2.x, v3.x);
    v.y = median(v1.y, v2.y, v3.y);

    if (v.x == v1.x && v.y == v1.y) || (v.x == v2.x && v.y == v2.y) || (v.x == v3.x && v.y == v3.y)
    {
        return;
    }

    v.x = v1.x;
    v.y = v1.y;
}

#[warn(clippy::indexing_slicing, reason = "hot function, use get_dbg")]
fn assign_median(
    out: &mut MvsOutput,
    in_idx: usize,
    out_idx: usize,
    in_1_offset: usize,
    in_2_offset: usize,
    // In theory, any of these could be negative, but in practice, only offset 3 is ever negative.
    in_3_offset: isize,
    out_offset: usize,
) {
    // SAFETY: block data is always transmuted to and from `MotionVector`s
    let blkin_1: MotionVector = unsafe {
        transmute::<[u8; MV_SIZE], _>(
            get_dbg(
                get_dbg(&out.block_data, in_idx + in_1_offset * MV_SIZE..),
                ..MV_SIZE,
            )
            .try_into()
            .expect("slice with incorrect length"),
        )
    };
    // SAFETY: block data is always transmuted to and from `MotionVector`s
    let blkin_2: MotionVector = unsafe {
        transmute::<[u8; MV_SIZE], _>(
            get_dbg(
                get_dbg(&out.block_data, in_idx + in_2_offset * MV_SIZE..),
                ..MV_SIZE,
            )
            .try_into()
            .expect("slice with incorrect length"),
        )
    };
    // SAFETY: block data is always transmuted to and from `MotionVector`s
    let blkin_3: MotionVector = unsafe {
        let start_idx = (in_idx as isize + in_3_offset * MV_SIZE as isize) as usize;
        transmute::<[u8; MV_SIZE], _>(
            get_dbg(get_dbg(&out.block_data, start_idx..), ..MV_SIZE)
                .try_into()
                .expect("slice with incorrect length"),
        )
    };
    // SAFETY: block data is always transmuted to and from `MotionVector`s
    let mut blkout: MotionVector = unsafe {
        transmute::<[u8; MV_SIZE], _>(
            get_dbg(
                get_dbg(&out.block_data, out_idx + out_offset * MV_SIZE..),
                ..MV_SIZE,
            )
            .try_into()
            .expect("slice with incorrect length"),
        )
    };
    get_median(&mut blkout, blkin_1, blkin_2, blkin_3);
    get_dbg_mut(
        get_dbg_mut(&mut out.block_data, out_idx + out_offset * MV_SIZE..),
        ..MV_SIZE,
    )
    .copy_from_slice(blkout.bytes());
}
