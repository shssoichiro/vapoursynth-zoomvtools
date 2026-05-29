use std::num::NonZeroUsize;

use anyhow::{Result, anyhow};

#[derive(Debug, Clone)]
pub struct FramePlane<T> {
    data: Box<[T]>,
    width: NonZeroUsize,
    height: NonZeroUsize,
    stride: NonZeroUsize,
}

impl<T> FramePlane<T> {
    #[inline]
    pub fn new(
        data: Box<[T]>,
        width: NonZeroUsize,
        height: NonZeroUsize,
        stride: NonZeroUsize,
    ) -> Result<Self> {
        let required_len = stride.get() * height.get();
        if data.len() < required_len {
            return Err(anyhow!(
                "plane data is shorter than stride * height: {} < {}",
                data.len(),
                required_len
            ));
        }

        Ok(Self {
            data,
            width,
            height,
            stride,
        })
    }

    #[must_use]
    #[inline]
    pub fn data(&self) -> &[T] {
        &self.data
    }

    #[must_use]
    #[inline]
    pub const fn width(&self) -> NonZeroUsize {
        self.width
    }

    #[must_use]
    #[inline]
    pub const fn height(&self) -> NonZeroUsize {
        self.height
    }

    #[must_use]
    #[inline]
    pub const fn stride(&self) -> NonZeroUsize {
        self.stride
    }
}

#[derive(Debug, Clone)]
pub struct Frame<T> {
    planes: [Option<FramePlane<T>>; 3],
}

impl<T> Frame<T> {
    #[must_use]
    #[inline]
    pub const fn new(planes: [Option<FramePlane<T>>; 3]) -> Self {
        Self { planes }
    }

    #[must_use]
    #[inline]
    pub fn plane(&self, plane: usize) -> Option<&FramePlane<T>> {
        self.planes.get(plane).and_then(Option::as_ref)
    }

    #[must_use]
    #[inline]
    pub const fn planes(&self) -> &[Option<FramePlane<T>>; 3] {
        &self.planes
    }

    #[inline]
    pub fn pitch(&self) -> Result<PlaneSizeTuple> {
        Ok((
            self.plane(0)
                .ok_or_else(|| anyhow!("owned frame is missing luma plane"))?
                .stride(),
            self.plane(1).map(FramePlane::stride),
            self.plane(2).map(FramePlane::stride),
        ))
    }

    #[must_use]
    #[inline]
    pub fn as_planes(&self) -> FramePlanes<'_, T> {
        FramePlanes::new(
            self.planes
                .each_ref()
                .map(|plane| plane.as_ref().map(|plane| PlaneRef::new(plane.data()))),
        )
    }

    #[inline]
    pub fn as_view(&self) -> Result<FrameView<'_, T>> {
        Ok(FrameView::new(self.as_planes(), self.pitch()?))
    }
}

#[derive(Debug)]
pub struct FrameView<'a, T> {
    planes: FramePlanes<'a, T>,
    pitch: PlaneSizeTuple,
}

impl<'a, T> FrameView<'a, T> {
    /// CONTRACT: `planes` and `pitch` must describe the same logical plane layout.
    /// Chroma pitch entries must be present if and only if the matching plane exists.
    #[must_use]
    #[inline]
    pub fn new(planes: FramePlanes<'a, T>, pitch: PlaneSizeTuple) -> Self {
        debug_assert!(
            planes.planes[0].is_some(),
            "FrameView requires a luma plane"
        );
        debug_assert_eq!(
            planes.planes[1].is_some(),
            pitch.1.is_some(),
            "FrameView planes and pitch must agree for chroma U"
        );
        debug_assert_eq!(
            planes.planes[2].is_some(),
            pitch.2.is_some(),
            "FrameView planes and pitch must agree for chroma V"
        );

        Self { planes, pitch }
    }

    #[must_use]
    #[inline]
    pub const fn pitch(&self) -> PlaneSizeTuple {
        self.pitch
    }

    #[must_use]
    #[inline]
    pub fn plane_count(&self) -> usize {
        self.planes
            .planes
            .iter()
            .rposition(Option::is_some)
            .map_or(0, |last_plane| last_plane + 1)
    }

    #[must_use]
    #[inline]
    pub const fn planes(&self) -> &FramePlanes<'a, T> {
        &self.planes
    }

    #[inline]
    pub fn plane(&self, plane: usize) -> Result<&'a [T]> {
        self.planes.plane(plane)
    }

    #[inline]
    pub fn pitch_for_plane(&self, plane: usize) -> Result<NonZeroUsize> {
        let pitch = match plane {
            0 => Some(self.pitch.0),
            1 => self.pitch.1,
            2 => self.pitch.2,
            _ => None,
        };

        pitch.ok_or_else(|| anyhow!("requested plane {plane} is not available"))
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PlaneRef<'a, T> {
    data: &'a [T],
}

impl<'a, T> PlaneRef<'a, T> {
    #[must_use]
    #[inline]
    pub const fn new(data: &'a [T]) -> Self {
        Self { data }
    }

    #[must_use]
    #[inline]
    pub const fn data(&self) -> &'a [T] {
        self.data
    }
}

#[derive(Debug)]
pub struct FramePlanes<'a, T> {
    planes: [Option<PlaneRef<'a, T>>; 3],
}

impl<'a, T> FramePlanes<'a, T> {
    #[must_use]
    #[inline]
    pub const fn new(planes: [Option<PlaneRef<'a, T>>; 3]) -> Self {
        Self { planes }
    }

    #[inline]
    pub fn plane(&self, plane: usize) -> Result<&'a [T]> {
        self.planes
            .get(plane)
            .and_then(|plane| plane.as_ref().map(PlaneRef::data))
            .ok_or_else(|| anyhow!("requested plane {plane} is not available"))
    }
}

#[derive(Debug)]
pub struct FramePlanesMut<'a, T> {
    planes: [Option<(*mut T, usize)>; 3],
    _marker: std::marker::PhantomData<&'a mut [T]>,
}

impl<'a, T> FramePlanesMut<'a, T> {
    #[must_use]
    #[inline]
    pub fn new(planes: [Option<&'a mut [T]>; 3]) -> Self {
        let planes = planes.map(|plane| plane.map(|plane| (plane.as_mut_ptr(), plane.len())));
        Self {
            planes,
            _marker: std::marker::PhantomData,
        }
    }

    #[inline]
    pub fn plane(&self, plane: usize) -> Result<&[T]> {
        let (ptr, len) = self
            .planes
            .get(plane)
            .and_then(|plane| *plane)
            .ok_or_else(|| anyhow!("requested plane {plane} is not available"))?;

        // SAFETY: `ptr,len` originate from a live mutable slice borrowed for `'a`.
        Ok(unsafe { std::slice::from_raw_parts(ptr.cast_const(), len) })
    }

    #[inline]
    pub fn plane_mut(&mut self, plane: usize) -> Result<&mut [T]> {
        let (ptr, len) = self
            .planes
            .get(plane)
            .and_then(|plane| *plane)
            .ok_or_else(|| anyhow!("requested plane {plane} is not available"))?;

        // SAFETY: `ptr,len` originate from a unique mutable slice borrowed for `'a`.
        Ok(unsafe { std::slice::from_raw_parts_mut(ptr, len) })
    }

    /// # Safety
    ///
    /// The caller must ensure the returned immutable and mutable slices are only used on
    /// non-overlapping logical regions of the same underlying plane.
    #[inline]
    pub unsafe fn plane_split(&mut self, plane: usize) -> Result<(&[T], &mut [T])> {
        let (ptr, len) = self
            .planes
            .get(plane)
            .and_then(|plane| *plane)
            .ok_or_else(|| anyhow!("requested plane {plane} is not available"))?;

        // SAFETY: Caller guarantees the immutable and mutable views are used on non-overlapping
        // logical regions, matching the previous VapourSynth-specific helper contract.
        unsafe {
            Ok((
                std::slice::from_raw_parts(ptr.cast_const(), len),
                std::slice::from_raw_parts_mut(ptr, len),
            ))
        }
    }
}

pub type PlaneSizeTuple = (NonZeroUsize, Option<NonZeroUsize>, Option<NonZeroUsize>);

#[cfg(test)]
mod tests {
    #![allow(clippy::indexing_slicing, reason = "allow in test files")]
    #![allow(clippy::unwrap_used, reason = "allow in test files")]

    use std::num::NonZeroUsize;

    use super::{Frame, FramePlanes, FramePlanesMut, PlaneRef};

    #[test]
    fn frame_planes_returns_requested_plane() {
        let y = [1u8, 2, 3, 4];
        let planes = FramePlanes::new([Some(PlaneRef::new(&y)), None, None]);

        assert_eq!(planes.plane(0).unwrap(), &y);
    }

    #[test]
    fn frame_planes_reports_missing_plane() {
        let planes = FramePlanes::<u8>::new([None, None, None]);

        let err = planes.plane(0).unwrap_err();
        assert!(
            err.to_string()
                .contains("requested plane 0 is not available")
        );
    }

    #[test]
    fn frame_planes_mut_can_write_plane() {
        let mut y = [0u8; 4];
        let mut planes = FramePlanesMut::new([Some(&mut y), None, None]);

        planes.plane_mut(0).unwrap().copy_from_slice(&[5, 6, 7, 8]);

        assert_eq!(planes.plane(0).unwrap(), &[5, 6, 7, 8]);
    }

    #[test]
    fn frame_planes_mut_split_exposes_shared_backing() {
        let mut y = [10u8, 20, 30, 40];
        let mut planes = FramePlanesMut::new([Some(&mut y), None, None]);

        // SAFETY: Test reads and writes disjoint logical usage through the returned views.
        let (src, dst) = unsafe { planes.plane_split(0).unwrap() };
        assert_eq!(src, &[10, 20, 30, 40]);
        dst[2] = 99;

        assert_eq!(planes.plane(0).unwrap(), &[10, 20, 99, 40]);
    }

    #[test]
    fn owned_frame_exposes_borrowed_frame_planes() {
        let y = super::FramePlane::new(
            vec![1u8, 2, 3, 4].into_boxed_slice(),
            NonZeroUsize::new(2).unwrap(),
            NonZeroUsize::new(2).unwrap(),
            NonZeroUsize::new(2).unwrap(),
        )
        .unwrap();
        let frame = super::Frame::new([Some(y), None, None]);

        let planes = frame.as_planes();

        assert_eq!(planes.plane(0).unwrap(), &[1, 2, 3, 4]);
    }

    #[test]
    fn owned_frame_rejects_plane_shorter_than_stride_times_height() {
        let err = super::FramePlane::new(
            vec![0u8; 3].into_boxed_slice(),
            NonZeroUsize::new(2).unwrap(),
            NonZeroUsize::new(2).unwrap(),
            NonZeroUsize::new(2).unwrap(),
        )
        .unwrap_err();

        assert!(
            err.to_string()
                .contains("plane data is shorter than stride * height")
        );
    }

    #[test]
    fn owned_frame_can_build_borrowed_view_with_pitch() {
        let y = super::FramePlane::new(
            vec![1u8, 2, 3, 4].into_boxed_slice(),
            NonZeroUsize::new(2).unwrap(),
            NonZeroUsize::new(2).unwrap(),
            NonZeroUsize::new(2).unwrap(),
        )
        .unwrap();
        let frame = Frame::new([Some(y), None, None]);

        let view = frame.as_view().unwrap();

        assert_eq!(view.plane(0).unwrap(), &[1, 2, 3, 4]);
        assert_eq!(view.pitch().0.get(), 2);
        assert!(view.pitch().1.is_none());
        assert!(view.pitch().2.is_none());
    }

    #[test]
    fn frame_view_reports_plane_count_and_pitch_per_plane() {
        let y = super::FramePlane::new(
            vec![1u8, 2, 3, 4, 5, 6].into_boxed_slice(),
            NonZeroUsize::new(2).unwrap(),
            NonZeroUsize::new(2).unwrap(),
            NonZeroUsize::new(3).unwrap(),
        )
        .unwrap();
        let u = super::FramePlane::new(
            vec![7u8, 8].into_boxed_slice(),
            NonZeroUsize::new(1).unwrap(),
            NonZeroUsize::new(1).unwrap(),
            NonZeroUsize::new(2).unwrap(),
        )
        .unwrap();
        let v = super::FramePlane::new(
            vec![9u8, 10].into_boxed_slice(),
            NonZeroUsize::new(1).unwrap(),
            NonZeroUsize::new(1).unwrap(),
            NonZeroUsize::new(2).unwrap(),
        )
        .unwrap();
        let frame = Frame::new([Some(y), Some(u), Some(v)]);

        let view = frame.as_view().unwrap();

        assert_eq!(view.plane_count(), 3);
        assert_eq!(view.pitch_for_plane(0).unwrap().get(), 3);
        assert_eq!(view.pitch_for_plane(1).unwrap().get(), 2);
        assert_eq!(view.pitch_for_plane(2).unwrap().get(), 2);
    }

    #[test]
    fn frame_view_reports_missing_chroma_pitch() {
        let y = super::FramePlane::new(
            vec![1u8, 2, 3, 4].into_boxed_slice(),
            NonZeroUsize::new(2).unwrap(),
            NonZeroUsize::new(2).unwrap(),
            NonZeroUsize::new(2).unwrap(),
        )
        .unwrap();
        let frame = Frame::new([Some(y), None, None]);

        let view = frame.as_view().unwrap();
        let err = view.pitch_for_plane(1).unwrap_err();

        assert_eq!(view.plane_count(), 1);
        assert!(
            err.to_string()
                .contains("requested plane 1 is not available")
        );
    }

    #[test]
    #[should_panic(expected = "FrameView planes and pitch must agree for chroma U")]
    fn frame_view_new_rejects_misaligned_chroma_u_pitch() {
        let y = [1u8, 2, 3, 4];
        let planes = FramePlanes::new([Some(PlaneRef::new(&y)), None, None]);

        let _ = super::FrameView::new(
            planes,
            (
                NonZeroUsize::new(2).unwrap(),
                Some(NonZeroUsize::new(1).unwrap()),
                None,
            ),
        );
    }
}
