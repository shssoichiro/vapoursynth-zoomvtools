# ZooMVTools Usage Guide

VapourSynth motion vector estimation plugin. Rust rewrite of MVTools for video super-resolution and motion analysis.

## Migrating from C plugin

The key difference is that parameters named `super` must be changed to `super_clip`, since `super` is a reserved keyword in Rust. Aside from this, usage should be compatible and only involve changing the plugin namespace.

## Filter Reference

### Super

Prepares a hierarchical multi-level "super" clip from source video for use by motion estimation and compensation functions.

The super clip contains multiple scaled-down versions of the input video, forming a pyramid structure. This enables hierarchical motion search, where motion is first estimated at coarse scales and then refined at finer scales. The super clip also includes padding and optional subpixel interpolation.

#### Arguments

- `clip` - Source video clip to process.

- `hpad` - Horizontal padding in pixels added to each side of frames. Padding allows motion estimation to work properly at frame borders where blocks would otherwise extend outside the frame. Default: 8.

- `vpad` - Vertical padding in pixels added to top and bottom of frames. Default: 8.

- `pel` - Subpixel motion estimation precision:
  - 1: Full pixel precision only
  - 2: Half-pixel precision (default)
  - 4: Quarter-pixel precision
    Higher precision gives more accurate motion vectors but requires more memory and computation. Default: 2.

- `levels` - Number of hierarchical pyramid levels to create. Each level is half the resolution of the previous. 0 means automatically use all possible levels based on block size. Default: 0.

- `chroma` - Whether to process chroma (color) planes (0/1). When false, only the luma plane is included in the super clip. Default: 1 (true).

- `sharp` - Subpixel interpolation method for pel > 1:
  - 0: Bilinear (soft, fast)
  - 1: Bicubic (sharper)
  - 2: Wiener (sharpest, default)
    Default: 2.

- `rfilter` - Hierarchical reduction (downscaling) filter:
  - 0: Simple averaging (fastest)
  - 1: Triangle filter
  - 2: Bilinear filter (default)
  - 3: Quadratic filter
  - 4: Cubic filter (smoothest)
    Higher values produce progressively smoother downscaled levels. Default: 2.

- `pelclip` - Optional externally upsampled clip to use instead of internal interpolation when pel > 1. Allows using custom upscaling algorithms like nnedi3. The pelclip must be pel times the resolution of the source clip. Default: None (use internal interpolation).

- `opt` - Optimization level. Exists for compatibility with original MVTools; this parameter is not used in zoomvtools.

---

### Analyse

Performs block-matching motion estimation on a prepared super clip, producing motion vector data for use by compensation functions.

The motion vectors describe how blocks of pixels move between frames. These vectors can then be used by other filters for tasks like temporal denoising, frame interpolation, or motion compensation.

#### Arguments

- `super_clip` - The hierarchical super clip created by the Super filter. This provides the multi-resolution representation needed for hierarchical motion search.

- `blksize` - Horizontal block size in pixels. Valid values: 4, 8, 16, 32. Larger blocks are less sensitive to noise and faster, but less accurate for complex motion. Default: 8.

- `blksizev` - Vertical block size in pixels. Valid values: 4, 8, 16, 32. Default: same as `blksize`.

- `levels` - Number of hierarchical levels to use for motion search. 0 means use all available levels from the super clip. Positive values specify exact number of levels. Default: 0.

- `search` - Motion search algorithm:
  - 0: OneTimeSearch - single step search, `searchparam` is the step size
  - 1: NStepSearch - N-step search where N = `searchparam`
  - 2: Logarithmic/Diamond search
  - 3: Exhaustive search - slowest but finds best SAD match
  - 4: Hexagon search (default) - good balance of speed and quality
  - 5: UMH (Uneven Multi Hexagon) search - similar to x264
  - 6: Horizontal exhaustive search
  - 7: Vertical exhaustive search
    Default: 4.

- `searchparam` - Search parameter controlling radius or step size depending on search algorithm. Default: 2.

- `pelsearch` - Subpixel search radius at finest level. Default: 0.

- `isb` - Search direction as boolean (0/1). When false (0), performs forward search (motion from previous frame to current). When true (1), performs backward search (motion from following frame to current). Default: 0 (false).

- `lambda` - Motion vector coherence penalty. Higher values produce smoother, more coherent vector fields at the cost of potentially higher SAD. Default depends on `truemotion`: 0 when false, `1000 * blksize * blksizev / 64` when true.

- `chroma` - Whether to include chroma planes in SAD calculations (0/1). Default: 1 (true).

- `delta` - Frame interval for motion search. 1 means adjacent frames, 2 means every other frame, etc. Negative or zero values specify a fixed reference frame index. Default: 1.

- `truemotion` - Preset mode as boolean (0/1). When true (1), optimizes for coherent, physically plausible motion fields. When false (0), optimizes purely for lowest SAD values. This affects defaults for lambda, lsad, pnew, plevel, and global. Default: 1 (true).

- `lsad` - SAD limit for lambda usage. Lambda penalty is reduced when the predictor's SAD exceeds this threshold. Default: 400 when truemotion=false, 1200 when truemotion=true.

- `plevel` - Lambda level scaling mode:
  - 0: No scaling
  - 1: Linear scaling with hierarchical level
  - 2: Quadratic scaling with hierarchical level
    Default: 0 when truemotion=false, 1 when truemotion=true.

- `global` - Whether to estimate and use global motion (pan/shift) as an additional predictor (0/1). Only estimates translation, not zoom or rotation. Default: 0 (false) when truemotion=false, 1 (true) when truemotion=true.

- `pnew` - Relative penalty (scaled to 256) for accepting a new candidate vector. A new vector must have `SAD + SAD * pnew / 256` lower than the current best to be accepted. Default: 0 when truemotion=false, 50 when truemotion=true.

- `pzero` - Relative penalty (scaled to 256) for the zero vector. Prevents replacing good predictors with zero vectors that have only slightly better SAD. Default: same as `pnew`.

- `pglobal` - Relative penalty (scaled to 256) for the global motion vector predictor. Default: 0.

- `overlap` - Horizontal block overlap in pixels. Must be even and at most half of `blksize`. Overlapping blocks provide finer motion detail. Default: 0.

- `overlapv` - Vertical block overlap in pixels. Must be even and at most half of `blksizev`. Default: same as `overlap`.

- `divide` - Post-processing block division mode:
  - 0: No division
  - 1: Divide each block into 4 subblocks, assign original vector to all
  - 2: Divide blocks and assign median vectors to subblocks
    Default: 0.

- `badsad` - SAD threshold for identifying "bad" blocks that need extended search. Value is scaled to 8x8 block size. Default: 10000 (effectively disabled). Recommended: 1000-2000 for noisy content.

- `badrange` - Extended search radius for bad blocks (in pixels). Positive values use UMH search, negative values use exhaustive search. Default: 24.

- `meander` - Whether to alternate block scan direction in rows (0/1). When true, scans left-to-right then right-to-left alternately, which can improve motion field coherence. Default: 1 (true).

- `trymany` - Whether to try starting searches from multiple predictors at coarser levels (0/1). Default: 0 (false).

- `fields` - Whether the input is field-based video (0/1). When true and pel=2, automatically corrects motion vectors for vertical field shift. Default: 0 (false).

- `tff` - Top field first flag for field-based video (0/1). Only used when `fields` is true. Indicates field order for proper motion vector correction.

- `search_coarse` - Search algorithm to use at coarse (non-finest) hierarchical levels. Uses same values as `search`. Default: 3 (exhaustive).

- `dct` - Block difference calculation mode:
  - 0: SAD (Sum of Absolute Differences) - spatial domain
  - 1-4: Various DCT-based metrics for handling brightness changes
  - 5-10: SATD (Sum of Absolute Transformed Differences) variants
    Default: 0.

- `opt` - Optimization level. Exists for compatibility with original MVTools; this parameter is not used in zoomvtools.

---

### Compensate

Performs full motion compensation of a frame using motion vectors produced by Analyse. Blocks from the reference frame are moved along their motion vectors to reach their positions in the current frame.

Motion compensation creates a frame where every object is placed in the same position as in the current frame. This enables strong temporal denoising even for fast-moving objects without producing artifacts and ghosting. The compensated frame can be used directly or combined with other frames for various processing tasks.

Overlapped blocks processing is implemented as windowed block summation to reduce blocking artifacts. Overlap values up to blksize/2 are supported.

#### Arguments

- `clip` - Source video clip to be compensated.

- `super_clip` - The hierarchical super clip created by the Super filter. Must match the clip used to generate the motion vectors.

- `vectors` - Motion vectors clip produced by Analyse. These vectors describe how blocks should be moved from the reference frame to the current frame.

- `scbehavior` - Scene change behavior as boolean (0/1). When true (1), the frame is left unchanged on scene change. When false (0), the reference frame is copied into the current one. Same behavior applies to right and bottom padded areas. Default: 1 (true).

- `thsad` - SAD threshold for safe (dummy) compensation. If a block's SAD exceeds this threshold, the block is considered "bad" and the source block is used instead of the compensated block. Value is scaled to block size 8x8. Default: 10000 (effectively disabled). Recommended: 200-1000 for filtering.

- `fields` - Whether the input is field-based video (0/1). When true and pel=2 or 4, adds appropriate vertical shifts (by half-pixel) of fields. Useful for deinterlacing applications. Default: 0 (false).

- `time` - Percent of motion compensation (0.0-100.0). Defines the time moment between the reference and current frame. 100.0 means full compensation, 50.0 means halfway interpolation. Default: 100.0.

- `thscd1` - Scene change detection threshold. SAD threshold that decides whether a block has changed between frames. When a block's SAD exceeds this value, it indicates potential scene change or unreliable motion estimation. Value is scaled to block size 8x8. Default: 400.

- `thscd2` - Scene change detection percentage threshold (0-255). Sets how many blocks must change for the frame to be considered a scene change. 0 means 0%, 255 means 100%. Default: 130 (~51%).

- `opt` - Optimization level. Exists for compatibility with original MVTools; this parameter is not used in zoomvtools.

- `tff` - Top field first flag for field-based video (0/1). Only used when `fields` is true. Indicates field order for proper motion vector correction.

---

### Degrain1

Performs temporal denoising with motion compensation using one previous and one next frame (temporal radius 1). Blocks from neighboring frames are motion compensated and then averaged with the current frame.

The weighting factors depend on the block's SAD (Sum of Absolute Differences) relative to the current frame. Blocks with SAD below `thsad` receive high weight and contribute more to the denoised output. Blocks with SAD above `thsad` receive zero weight, meaning only the original pixels are used. This prevents ghosting artifacts on blocks with unreliable motion estimates.

Overlapped blocks processing is supported and reduces blocking artifacts through windowed block summation (similar to FFT3DFilter).

This is the fastest Degrain filter but provides the least temporal denoising. For stronger denoising, use Degrain2 or Degrain3.

#### Arguments

- `clip` - Source video clip to be denoised.

- `super_clip` - The hierarchical super clip created by the Super filter. Must match the clip used to generate the motion vectors.

- `mvbw` - Backward motion vectors clip produced by Analyse (motion from next frame to current frame).

- `mvfw` - Forward motion vectors clip produced by Analyse (motion from previous frame to current frame).

- `thsad` - SAD threshold for denoising weight. Blocks with SAD above this threshold have zero weight (no denoising contribution). Blocks with low SAD receive the highest weight. Value is scaled to 8x8 block size. Low values can result in staggered denoising, high values in ghosting. Default: 400.

- `thsadc` - Chroma SAD threshold. When set, this overrides `thsad` for chroma planes while `thsad` applies to luma. Default: same as `thsad`.

- `plane` - Color planes to process:
  - 0: Luma only
  - 1: Chroma U only
  - 2: Chroma V only
  - 3: Both chroma planes
  - 4: All planes (default)

- `limit` - Maximum pixel value change for luma (post-process clamp). Prevents artifacts from overly aggressive denoising. Default: 255 (no limit).

- `limitc` - Maximum pixel value change for chroma. Default: same as `limit`.

- `thscd1` - Scene change detection threshold. SAD threshold for identifying changed blocks. Value is scaled to block size 8x8. Default: 400.

- `thscd2` - Scene change detection percentage threshold (0-255). Sets how many blocks must change for the frame to be considered a scene change. 0 means 0%, 255 means 100%. Default: 130 (~51%).

- `opt` - Optimization level. Exists for compatibility with original MVTools; this parameter is not used in zoomvtools.

---

### Degrain2

Performs temporal denoising with motion compensation using two previous and two next frames (temporal radius 2). Blocks from neighboring frames are motion compensated and then averaged with the current frame.

The weighting factors depend on the block's SAD (Sum of Absolute Differences) relative to the current frame. Blocks with SAD below `thsad` receive high weight and contribute more to the denoised output. Blocks with SAD above `thsad` receive zero weight, meaning only the original pixels are used. This prevents ghosting artifacts on blocks with unreliable motion estimates.

Overlapped blocks processing is supported and reduces blocking artifacts through windowed block summation (similar to FFT3DFilter).

This filter uses twice as many frames as Degrain1, providing stronger temporal denoising at the cost of increased computation. For even stronger denoising, use Degrain3.

#### Arguments

- `clip` - Source video clip to be denoised.

- `super_clip` - The hierarchical super clip created by the Super filter. Must match the clip used to generate the motion vectors.

- `mvbw` - Backward motion vectors clip (delta=1) produced by Analyse.

- `mvfw` - Forward motion vectors clip (delta=1) produced by Analyse.

- `mvbw2` - Backward motion vectors clip (delta=2) produced by Analyse.

- `mvfw2` - Forward motion vectors clip (delta=2) produced by Analyse.

- `thsad` - SAD threshold for denoising weight. Blocks with SAD above this threshold have zero weight. Value is scaled to 8x8 block size. Default: 400.

- `thsadc` - Chroma SAD threshold. When set, this overrides `thsad` for chroma planes. Default: same as `thsad`.

- `plane` - Color planes to process:
  - 0: Luma only
  - 1: Chroma U only
  - 2: Chroma V only
  - 3: Both chroma planes
  - 4: All planes (default)

- `limit` - Maximum pixel value change for luma. Default: 255 (no limit).

- `limitc` - Maximum pixel value change for chroma. Default: same as `limit`.

- `thscd1` - Scene change detection threshold. Default: 400.

- `thscd2` - Scene change detection percentage threshold (0-255). Default: 130.

- `opt` - Optimization level. Exists for compatibility with original MVTools; this parameter is not used in zoomvtools.

---

### Degrain3

Performs temporal denoising with motion compensation using three previous and three next frames (temporal radius 3). Blocks from neighboring frames are motion compensated and then averaged with the current frame.

The weighting factors depend on the block's SAD (Sum of Absolute Differences) relative to the current frame. Blocks with SAD below `thsad` receive high weight and contribute more to the denoised output. Blocks with SAD above `thsad` receive zero weight, meaning only the original pixels are used. This prevents ghosting artifacts on blocks with unreliable motion estimates.

Overlapped blocks processing is supported and reduces blocking artifacts through windowed block summation (similar to FFT3DFilter).

This is the strongest and slowest Degrain filter, providing the most aggressive temporal denoising by considering six neighboring frames. Use for very noisy content where maximum denoising is desired.

#### Arguments

- `clip` - Source video clip to be denoised.

- `super_clip` - The hierarchical super clip created by the Super filter. Must match the clip used to generate the motion vectors.

- `mvbw` - Backward motion vectors clip (delta=1) produced by Analyse.

- `mvfw` - Forward motion vectors clip (delta=1) produced by Analyse.

- `mvbw2` - Backward motion vectors clip (delta=2) produced by Analyse.

- `mvfw2` - Forward motion vectors clip (delta=2) produced by Analyse.

- `mvbw3` - Backward motion vectors clip (delta=3) produced by Analyse.

- `mvfw3` - Forward motion vectors clip (delta=3) produced by Analyse.

- `thsad` - SAD threshold for denoising weight. Blocks with SAD above this threshold have zero weight. Value is scaled to 8x8 block size. Default: 400.

- `thsadc` - Chroma SAD threshold. When set, this overrides `thsad` for chroma planes. Default: same as `thsad`.

- `plane` - Color planes to process:
  - 0: Luma only
  - 1: Chroma U only
  - 2: Chroma V only
  - 3: Both chroma planes
  - 4: All planes (default)

- `limit` - Maximum pixel value change for luma. Default: 255 (no limit).

- `limitc` - Maximum pixel value change for chroma. Default: same as `limit`.

- `thscd1` - Scene change detection threshold. Default: 400.

- `thscd2` - Scene change detection percentage threshold (0-255). Default: 130.

- `opt` - Optimization level. Exists for compatibility with original MVTools; this parameter is not used in zoomvtools.

---

### Degrain4

Performs temporal denoising with motion compensation using four previous and four next frames (temporal radius 4). This extends the Degrain3 approach by considering even more temporal context for denoising.

The weighting factors depend on the block's SAD (Sum of Absolute Differences) relative to the current frame. Blocks with SAD below `thsad` receive high weight and contribute more to the denoised output. Blocks with SAD above `thsad` receive zero weight, meaning only the original pixels are used. This prevents ghosting artifacts on blocks with unreliable motion estimates.

Overlapped blocks processing is supported and reduces blocking artifacts through windowed block summation.

This filter uses eight motion vector clips (four forward, four backward) for the widest temporal context. It is significantly slower than Degrain1-3.

#### Arguments

- `clip` - Source video clip to be denoised.

- `super_clip` - The hierarchical super clip created by the Super filter. Must match the clip used to generate the motion vectors.

- `mvbw` - Backward motion vectors clip (delta=1) produced by Analyse.

- `mvfw` - Forward motion vectors clip (delta=1) produced by Analyse.

- `mvbw2` - Backward motion vectors clip (delta=2) produced by Analyse.

- `mvfw2` - Forward motion vectors clip (delta=2) produced by Analyse.

- `mvbw3` - Backward motion vectors clip (delta=3) produced by Analyse.

- `mvfw3` - Forward motion vectors clip (delta=3) produced by Analyse.

- `mvbw4` - Backward motion vectors clip (delta=4) produced by Analyse.

- `mvfw4` - Forward motion vectors clip (delta=4) produced by Analyse.

- `thsad` - SAD threshold for denoising weight. Blocks with SAD above this threshold have zero weight. Value is scaled to 8x8 block size. Default: 400.

- `thsadc` - Chroma SAD threshold. When set, this overrides `thsad` for chroma planes. Default: same as `thsad`.

- `plane` - Color planes to process:
  - 0: Luma only
  - 1: Chroma U only
  - 2: Chroma V only
  - 3: Both chroma planes
  - 4: All planes (default)

- `limit` - Maximum pixel value change for luma. Default: 255 (no limit).

- `limitc` - Maximum pixel value change for chroma. Default: same as `limit`.

- `thscd1` - Scene change detection threshold. Default: 400.

- `thscd2` - Scene change detection percentage threshold (0-255). Default: 130.

- `opt` - Optimization level. Exists for compatibility with original MVTools; this parameter is not used in zoomvtools.

---

### Degrain5

Performs temporal denoising with motion compensation using five previous and five next frames (temporal radius 5). This extends the Degrain4 approach by considering five frames of temporal context on each side.

The weighting factors depend on the block's SAD (Sum of Absolute Differences) relative to the current frame. Blocks with SAD below `thsad` receive high weight and contribute more to the denoised output. Blocks with SAD above `thsad` receive zero weight, meaning only the original pixels are used. This prevents ghosting artifacts on blocks with unreliable motion estimates.

Overlapped blocks processing is supported and reduces blocking artifacts through windowed block summation.

This filter uses ten motion vector clips (five forward, five backward) for extensive temporal denoising. It is much slower than the lower Degrain variants.

#### Arguments

- `clip` - Source video clip to be denoised.

- `super_clip` - The hierarchical super clip created by the Super filter. Must match the clip used to generate the motion vectors.

- `mvbw` - Backward motion vectors clip (delta=1) produced by Analyse.

- `mvfw` - Forward motion vectors clip (delta=1) produced by Analyse.

- `mvbw2` - Backward motion vectors clip (delta=2) produced by Analyse.

- `mvfw2` - Forward motion vectors clip (delta=2) produced by Analyse.

- `mvbw3` - Backward motion vectors clip (delta=3) produced by Analyse.

- `mvfw3` - Forward motion vectors clip (delta=3) produced by Analyse.

- `mvbw4` - Backward motion vectors clip (delta=4) produced by Analyse.

- `mvfw4` - Forward motion vectors clip (delta=4) produced by Analyse.

- `mvbw5` - Backward motion vectors clip (delta=5) produced by Analyse.

- `mvfw5` - Forward motion vectors clip (delta=5) produced by Analyse.

- `thsad` - SAD threshold for denoising weight. Blocks with SAD above this threshold have zero weight. Value is scaled to 8x8 block size. Default: 400.

- `thsadc` - Chroma SAD threshold. When set, this overrides `thsad` for chroma planes. Default: same as `thsad`.

- `plane` - Color planes to process:
  - 0: Luma only
  - 1: Chroma U only
  - 2: Chroma V only
  - 3: Both chroma planes
  - 4: All planes (default)

- `limit` - Maximum pixel value change for luma. Default: 255 (no limit).

- `limitc` - Maximum pixel value change for chroma. Default: same as `limit`.

- `thscd1` - Scene change detection threshold. Default: 400.

- `thscd2` - Scene change detection percentage threshold (0-255). Default: 130.

- `opt` - Optimization level. Exists for compatibility with original MVTools; this parameter is not used in zoomvtools.

---

### Degrain6

Performs temporal denoising with motion compensation using six previous and six next frames (temporal radius 6). This provides the maximum temporal context for denoising among the Degrain family of filters.

The weighting factors depend on the block's SAD (Sum of Absolute Differences) relative to the current frame. Blocks with SAD below `thsad` receive high weight and contribute more to the denoised output. Blocks with SAD above `thsad` receive zero weight, meaning only the original pixels are used. This prevents ghosting artifacts on blocks with unreliable motion estimates.

Overlapped blocks processing is supported and reduces blocking artifacts through windowed block summation.

This filter uses twelve motion vector clips (six forward, six backward) for the most extensive temporal denoising. It is the slowest Degrain filter and should only be used for extremely noisy content where maximum denoising is needed.

#### Arguments

- `clip` - Source video clip to be denoised.

- `super_clip` - The hierarchical super clip created by the Super filter. Must match the clip used to generate the motion vectors.

- `mvbw` - Backward motion vectors clip (delta=1) produced by Analyse.

- `mvfw` - Forward motion vectors clip (delta=1) produced by Analyse.

- `mvbw2` - Backward motion vectors clip (delta=2) produced by Analyse.

- `mvfw2` - Forward motion vectors clip (delta=2) produced by Analyse.

- `mvbw3` - Backward motion vectors clip (delta=3) produced by Analyse.

- `mvfw3` - Forward motion vectors clip (delta=3) produced by Analyse.

- `mvbw4` - Backward motion vectors clip (delta=4) produced by Analyse.

- `mvfw4` - Forward motion vectors clip (delta=4) produced by Analyse.

- `mvbw5` - Backward motion vectors clip (delta=5) produced by Analyse.

- `mvfw5` - Forward motion vectors clip (delta=5) produced by Analyse.

- `mvbw6` - Backward motion vectors clip (delta=6) produced by Analyse.

- `mvfw6` - Forward motion vectors clip (delta=6) produced by Analyse.

- `thsad` - SAD threshold for denoising weight. Blocks with SAD above this threshold have zero weight. Value is scaled to 8x8 block size. Default: 400.

- `thsadc` - Chroma SAD threshold. When set, this overrides `thsad` for chroma planes. Default: same as `thsad`.

- `plane` - Color planes to process:
  - 0: Luma only
  - 1: Chroma U only
  - 2: Chroma V only
  - 3: Both chroma planes
  - 4: All planes (default)

- `limit` - Maximum pixel value change for luma. Default: 255 (no limit).

- `limitc` - Maximum pixel value change for chroma. Default: same as `limit`.

- `thscd1` - Scene change detection threshold. Default: 400.

- `thscd2` - Scene change detection percentage threshold (0-255). Default: 130.

- `opt` - Optimization level. Exists for compatibility with original MVTools; this parameter is not used in zoomvtools.

---

### Finest

Extracts the finest hierarchical level from a super clip, returning a video clip at the highest resolution available in the multi-resolution pyramid.

The Super filter creates a hierarchical representation of the source video with multiple scaled levels for efficient motion estimation. Finest extracts only the finest (highest resolution) level from this pyramid, upsampled by the pel factor specified during Super creation. This is useful when you need access to the high-resolution frame data stored in the super clip for other processing.

The output clip has dimensions `(width + 2*hpad) * pel` by `(height + 2*vpad) * pel`, where hpad and vpad are the padding values and pel is the subpixel precision factor from the Super filter.

#### Arguments

- `super_clip` - The hierarchical super clip created by the Super filter. This clip contains the multi-resolution pyramid data.

---

### Flow

Performs motion compensation by pixels (not blocks) using motion vectors. Motion vectors for every pixel are calculated by bilinear interpolation of motion vectors from the current and neighboring blocks based on pixel position.

This produces a motion-compensated frame where pixels are moved (flowed) along their vectors from the reference frame to their positions in the current frame. Unlike block-based compensation (Compensate), this method produces no blocking artifacts and is well-suited for denoising. However, it can sometimes create deformed pictures when motion estimation is inaccurate. True motion estimation is strongly recommended for this filter.

#### Arguments

- `clip` - Source video clip to be compensated.

- `super_clip` - The hierarchical super clip created by the Super filter. Must match the clip used to generate the motion vectors.

- `vectors` - Motion vectors clip produced by Analyse.

- `time` - Percent of motion compensation (0.0-100.0). Defines the time moment between the reference and current frame. 100.0 means full compensation, 50.0 means halfway interpolation. Default: 100.0.

- `mode` - Compensation mode:
  - 0: Fetch pixels to every destination position (default, producing mode). Pixels are gathered from the reference frame based on motion vectors.
  - 1: Shift pixels from every source position (debug/learning mode). Pixels are pushed from the reference frame along motion vectors, leaving some empty spaces with null intensity. Can be used for occlusion mask creation.

- `fields` - Whether the input is field-based video (0/1). When true and pel=2 or 4, adds appropriate vertical shifts (by half-pixel) of fields. Useful for deinterlacing applications. Default: 0 (false).

- `thscd1` - Scene change detection threshold. SAD threshold for identifying changed blocks. Value is scaled to block size 8x8. Default: 400.

- `thscd2` - Scene change detection percentage threshold (0-255). Sets how many blocks must change for the frame to be considered a scene change. 0 means 0%, 255 means 100%. Default: 130 (~51%).

- `opt` - Optimization level. Exists for compatibility with original MVTools; this parameter is not used in zoomvtools.

- `tff` - Top field first flag for field-based video (0/1). Only used when `fields` is true. Indicates field order for proper motion vector correction.

---

### FlowBlur

Experimental motion blur function that simulates finite shutter time (film effect). Uses backward and forward motion vectors to create and overlay multiple copies of partially compensated pixels at intermediate time moments within a blurring interval around the current frame.

This filter uses pixel-based motion compensation (like Flow) to create motion blur. True motion estimation is strongly recommended for best results.

#### Arguments

- `clip` - Source video clip.

- `super_clip` - The hierarchical super clip created by the Super filter.

- `mvbw` - Backward motion vectors clip produced by Analyse (motion from next frame to current).

- `mvfw` - Forward motion vectors clip produced by Analyse (motion from previous frame to current).

- `blur` - Blur time interval between frames as a percentage of the frame interval. Represents the open shutter time. Default: 50.0.

- `prec` - Blur precision in pixel units. Maximum step between compensated blurred pixels. Lower values create more precise blur but require more computation. Default: 1 (most precise).

- `thscd1` - Scene change detection threshold. SAD threshold for identifying changed blocks. Value is scaled to block size 8x8. Default: 400.

- `thscd2` - Scene change detection percentage threshold (0-255). Sets how many blocks must change for the frame to be considered a scene change. Default: 130 (~51%).

- `opt` - Optimization level. Exists for compatibility with original MVTools; this parameter is not used in zoomvtools.

---

### FlowInter

Motion interpolation function that creates intermediate frames between the current and next frame. Uses backward and forward motion vectors to create a picture at some intermediate time moment between frames.

This filter uses pixel-based motion compensation (like Flow) from both frames. Internal forward and backward occlusion masks and time-weighted factors are used to produce output with minimal artifacts. True motion estimation is strongly recommended.

#### Arguments

- `clip` - Source video clip.

- `super_clip` - The hierarchical super clip created by the Super filter.

- `mvbw` - Backward motion vectors clip produced by Analyse.

- `mvfw` - Forward motion vectors clip produced by Analyse.

- `time` - Interpolation time position between frames as a percentage (0.0-100.0). 50.0 means halfway between frames, 0.0 means current frame, 100.0 means next frame. Default: 50.0.

- `ml` - Mask scale parameter. Lower values correspond to a stronger occlusion mask (similar to Mask function's ml parameter). Use this to tune and debug occlusion detection. Default: 100.0.

- `blend` - Scene change behavior as boolean (0/1). When true (1), blends frames at scene changes (like ConvertFPS). When false (0), repeats the last frame (like ChangeFPS). Default: 1 (true).

- `thscd1` - Scene change detection threshold. SAD threshold for identifying changed blocks. Value is scaled to block size 8x8. Default: 400.

- `thscd2` - Scene change detection percentage threshold (0-255). Sets how many blocks must change for the frame to be considered a scene change. Default: 130 (~51%).

- `opt` - Optimization level. Exists for compatibility with original MVTools; this parameter is not used in zoomvtools.

---

### FlowFPS

Changes the framerate (FPS) of the clip by interpolating frames using motion vectors. Uses backward and forward motion vectors to create interpolated pictures at intermediate time moments between frames.

This filter uses pixel-based motion compensation (like Flow, FlowInter). Internal forward and backward occlusion masks and time-weighted factors minimize artifacts. True motion estimation is strongly recommended.

#### Arguments

- `clip` - Source video clip.

- `super_clip` - The hierarchical super clip created by the Super filter.

- `mvbw` - Backward motion vectors clip produced by Analyse.

- `mvfw` - Forward motion vectors clip produced by Analyse.

- `num` - Output clip FPS numerator. Default: 25.

- `den` - FPS denominator. Resultant fps = num/den. When num or den is 0, doubled FPS of input clip is assumed. For example, for doubled NTSC (2*29.97), use num=60000 and den=1001. For doubled NTSC FILM (2*23.976), use num=48000 and den=1001. Default: 1.

- `mask` - Processing mask mode:
  - 0: Simple backward and forward occlusion masks (fastest, used in versions up to 1.4.x).
  - 1: Similar masks with additional switching to static zero vectors at occlusion areas (similar to v1.5.x).
  - 2: Uses extra vectors from adjacent frames to decrease object halo at occlusion areas (slowest, default since v1.8).
    Default: 2.

- `ml` - Mask scale parameter. Higher values correspond to a weaker occlusion mask (as in Mask function). Use to tune and debug occlusion detection. Default: 100.0.

- `blend` - Scene change behavior as boolean (0/1). When true (1), blends frames at scene changes (like ConvertFPS). When false (0), repeats the last frame (like ChangeFPS). Default: 1 (true).

- `thscd1` - Scene change detection threshold. SAD threshold for identifying changed blocks. Value is scaled to block size 8x8. Default: 400.

- `thscd2` - Scene change detection percentage threshold (0-255). Sets how many blocks must change for the frame to be considered a scene change. Default: 130 (~51%).

- `opt` - Optimization level. Exists for compatibility with original MVTools; this parameter is not used in zoomvtools.

---

### BlockFPS

Changes the framerate (FPS) of the clip using block-based partial motion compensation. Uses backward and forward motion vectors to create interpolated pictures at intermediate time moments between frames.

Unlike FlowFPS which uses pixel-based compensation, BlockFPS uses block-based compensation which is usually faster but may produce blocking artifacts if overlap is not used. Internal forward and backward masks and time-weighted factors are used. True motion estimation is strongly recommended. Some pixels at the right and bottom not entirely covered by blocks will be produced by frame blending.

#### Arguments

- `clip` - Source video clip.

- `super_clip` - The hierarchical super clip created by the Super filter.

- `mvbw` - Backward motion vectors clip produced by Analyse.

- `mvfw` - Forward motion vectors clip produced by Analyse.

- `num` - Output clip FPS numerator. Default: 25.

- `den` - FPS denominator. Resultant fps = num/den. When num or den is 0, doubled FPS of input clip is assumed. Default: 1.

- `mode` - Processing mode:
  - 0: Average of fetched forward and backward partial motion compensation (fastest).
  - 1: Static median.
  - 2: Dynamic median.
  - 3: Time-weighted combination of fetched forward blocks masked by shifted backward and fetched backward masked by shifted forward (default).
  - 4: Mode 3 mixed with simple static time average by occlusion mask of shifted blocks.
  - 5: Occlusion mask (for debug).
  - 6-8: Modes like 3-5 but SAD mask is used as occlusion mask.
    Default: 0.

- `ml` - Mask scale factor. Default: 100.0.

- `blend` - Scene change behavior as boolean (0/1). When true (1), blends frames at scene changes (like ConvertFPS). When false (0), repeats the last frame (like ChangeFPS). Default: 1 (true).

- `thscd1` - Scene change detection threshold. SAD threshold for identifying changed blocks. Value is scaled to block size 8x8. Default: 400.

- `thscd2` - Scene change detection percentage threshold (0-255). Sets how many blocks must change for the frame to be considered a scene change. Default: 130 (~51%).

- `opt` - Optimization level. Exists for compatibility with original MVTools; this parameter is not used in zoomvtools.

---

### Mask

Creates a mask clip from motion vector data. The mask is defined by block motion data but is interpolated to fit the full frame size. Mask values range from 0 (minimum) to 255 (maximum).

The mask can visualize various aspects of motion estimation quality and characteristics, making it useful for debugging motion estimation and for selective filtering based on motion.

#### Arguments

- `clip` - Source video clip.

- `vectors` - Motion vectors clip produced by Analyse.

- `kind` - Type of mask to create:
  - 0: Motion mask based on vector length (default). Longer vectors produce higher mask values. Value 0 means no motion, 255 means maximum motion.
  - 1: SAD mask based on sum of absolute differences. Useful for finding problem areas with unreliable motion estimation.
  - 2: Occlusion mask showing areas with motion discontinuities (bad blocks due to rupture or tensile motion). Uses normalized sum of positive block motion differences.
  - 3: Horizontal motion component in pel units, offset by 128 (so 128 = zero horizontal motion, < 128 = leftward, > 128 = rightward).
  - 4: Vertical motion component in pel units, offset by 128 (so 128 = zero vertical motion, < 128 = upward, > 128 = downward).
  - 5: Motion colormap where U and V chroma planes show X and Y motion components respectively (in pel units plus 128).
    Default: 0.

- `ml` - Motion scale parameter. Defines the threshold at which mask values saturate to 255. For kind=0, when vector length equals or exceeds `ml`, output becomes 255. Lower values result in lower mask output for the same motion. Default: 100.0.

- `gamma` - Exponent for the output-to-input relation. Gamma=1.0 gives linear scaling, gamma=2.0 gives quadratic scaling. Use values > 1 to compress the lower range and expand the upper range. Default: 1.0.

- `time` - Percent of motion compensation (0.0-100.0). Defines the time moment between the reference and current frame for partial compensation. Default: 100.0.

- `ysc` - Mask value for scene change frames (0-255). Default: 0.

- `thscd1` - Scene change detection threshold. SAD threshold for identifying changed blocks. Value is scaled to block size 8x8. Default: 400.

- `thscd2` - Scene change detection percentage threshold (0-255). Sets how many blocks must change for the frame to be considered a scene change. 0 means 0%, 255 means 100%. Default: 130 (~51%).

- `opt` - Optimization level. Exists for compatibility with original MVTools; this parameter is not used in zoomvtools.

---

### Recalculate

Refines and recalculates motion data of previously estimated motion vectors with different super clip or new parameters (e.g., smaller block size).

This two-stage method can provide more stable and robust motion estimation. The refining occurs at the finest hierarchical level only. Interpolated vectors from the old blocks are used as predictors for new vectors, with recalculation of SAD values. Only bad quality vectors with SAD above the threshold `thsad` will be re-estimated by search.

#### Arguments

- `super_clip` - The hierarchical super clip created by the Super filter. This should match the clip used for the original motion vector estimation.

- `vectors` - Motion vectors clip produced by Analyse (or a previous Recalculate). These vectors will be refined and used as predictors.

- `thsad` - SAD threshold for re-estimating bad quality vectors. Vectors with SAD above this threshold will be re-estimated by search. Value should be reduced (scaled) to block size 8x8. Default: 200.

- `smooth` - Method for dividing coarse blocks to smaller blocks:
  - 0: Use motion of the nearest block
  - 1: Bilinear interpolation of 4 neighbors (default)

- `blksize` - Horizontal block size in pixels for recalculation. Valid values: 4, 8, 16, 32. Default: 8.

- `blksizev` - Vertical block size in pixels. Valid values: 4, 8, 16, 32. Default: same as `blksize`.

- `search` - Motion search algorithm (same values as Analyse):
  - 0: OneTimeSearch - single step search, `searchparam` is the step size
  - 1: NStepSearch - N-step search where N = `searchparam`
  - 2: Logarithmic/Diamond search
  - 3: Exhaustive search - slowest but finds best SAD match
  - 4: Hexagon search (default) - good balance of speed and quality
  - 5: UMH (Uneven Multi Hexagon) search - similar to x264
  - 6: Horizontal exhaustive search
  - 7: Vertical exhaustive search
    Default: 4.

- `searchparam` - Search parameter controlling radius or step size depending on search algorithm. Default: 2.

- `lambda` - Motion vector coherence penalty. Higher values produce smoother, more coherent vector fields. Default depends on `truemotion`.

- `chroma` - Whether to include chroma planes in SAD calculations (0/1). Default: 1 (true).

- `truemotion` - Preset mode as boolean (0/1). When true (1), optimizes for coherent, physically plausible motion fields. When false (0), optimizes purely for lowest SAD values. Default: 1 (true).

- `pnew` - Relative penalty (scaled to 256) for accepting a new candidate vector. A new vector must have `SAD + SAD * pnew / 256` lower than the current best to be accepted. Default: 0 when truemotion=false, 50 when truemotion=true.

- `overlap` - Horizontal block overlap in pixels. Must be even and at most half of `blksize`. Default: 0.

- `overlapv` - Vertical block overlap in pixels. Must be even and at most half of `blksizev`. Default: same as `overlap`.

- `divide` - Post-processing block division mode:
  - 0: No division
  - 1: Divide each block into 4 subblocks, assign original vector to all
  - 2: Divide blocks and assign median vectors to subblocks
    Default: 0.

- `meander` - Whether to alternate block scan direction in rows (0/1). When true, scans left-to-right then right-to-left alternately, which can improve motion field coherence. Default: 1 (true).

- `fields` - Whether the input is field-based video (0/1). When true and pel=2, automatically corrects motion vectors for vertical field shift. Default: 0 (false).

- `tff` - Top field first flag for field-based video (0/1). Only used when `fields` is true. Indicates field order for proper motion vector correction.

- `dct` - Block difference calculation mode:
  - 0: SAD (Sum of Absolute Differences) - spatial domain
  - 1-4: Various DCT-based metrics for handling brightness changes
  - 5-10: SATD (Sum of Absolute Transformed Differences) variants
    Default: 0.

- `opt` - Optimization level. Exists for compatibility with original MVTools; this parameter is not used in zoomvtools.

---

### SCDetection

Creates a scene detection mask clip from motion vectors data. The output mask is created on both luma and chroma planes. Output is 0 when no scene change is detected.

This filter is useful for identifying scene changes in video processing pipelines.

#### Arguments

- `clip` - Source video clip.

- `vectors` - Motion vectors clip produced by Analyse.

- `thscd1` - Scene change detection threshold. SAD threshold that decides whether a block has changed between frames. When a block's SAD exceeds this value, it indicates potential scene change or unreliable motion estimation. Value is scaled to block size 8x8. Default: 400.

- `thscd2` - Scene change detection percentage threshold (0-255). Sets how many blocks must change for the frame to be considered a scene change. 0 means 0%, 255 means 100%. Default: 130 (~51%).

---

### DepanAnalyse

Analyzes motion vectors to estimate global motion (pan, zoom, rotation) and outputs data in a format compatible with the Depan plugin family. Inter-frame global motion is estimated by an iterative procedure using only good blocks.

Rejected blocks include those near frame borders, blocks rejected by mask, blocks with high SAD (by thscd1), and blocks with motion different from neighbors or global motion. The estimated global motion is set to null for frames with large motion error or at scene changes.

#### Arguments

- `clip` - Source video clip.

- `vectors` - Motion vectors clip produced by Analyse.

- `mask` - Optional mask clip used to set the weight of block vectors. Pixels in the mask determine block weights (use deep black to reject blocks). If not provided, 4 blocks at every border are rejected.

- `zoom` - Whether to estimate zoom (scaling) as part of global motion (0/1). Default: 1 (true).

- `rot` - Whether to estimate rotation as part of global motion (0/1). Default: 1 (true).

- `pixaspect` - Pixel aspect ratio. Use 1.094 for standard PAL, 0.911 for standard NTSC. Default: 1.0.

- `error` - Maximum mean motion difference allowed. If the motion error exceeds this value, global motion estimation is disabled for that frame. Default: 15.0.

- `info` - Whether to display global motion info for debugging (0/1). Default: 0 (false).

- `wrong` - Limit to disable blocks that are very different from neighbors. Blocks with motion significantly different from their neighbors are rejected. Default: 10.0.

- `zerow` - Weight of zero motion vectors. Used to decrease the influence of zero vectors in global motion estimation. Default: 0.05.

- `thscd1` - Scene change detection threshold. SAD threshold for identifying changed blocks. Value is scaled to block size 8x8. Default: 400.

- `thscd2` - Scene change detection percentage threshold (0-255). Sets how many blocks must change for the frame to be considered a scene change. Default: 130 (~51%).

- `fields` - Whether the input is field-based video (0/1). For global motion estimation of interlaced source, you must separate fields. Default: 0 (false).

- `tff` - Top field first flag for field-based video (0/1). Only used when `fields` is true. Indicates field order.

---

### DepanEstimate

Estimates global motion (pan, zoom, rotation) directly from video frames without requiring pre-calculated motion vectors. Uses phase correlation method in a given window.

This filter analyzes frame-to-frame motion to estimate camera movement including translation (pan), scaling (zoom), and rotation. The output is compatible with DepanCompensate and DepanStabilise for stabilization workflows.

#### Arguments

- `clip` - Source video clip.

- `trust` - Trust factor for motion estimation. Higher values make the filter more confident in its estimates. Default: 4.0.

- `winx` - Width of the estimation window in pixels. Default: half of frame width.

- `winy` - Height of the estimation window in pixels. Default: half of frame height.

- `wleft` - Left position of the estimation window in pixels. Default: centered.

- `wtop` - Top position of the estimation window in pixels. Default: centered.

- `dxmax` - Maximum horizontal motion in pixels. Motion estimates beyond this limit are clamped. Default: 60.

- `dymax` - Maximum vertical motion in pixels. Default: 40.

- `zoommax` - Maximum zoom factor (as percentage deviation from 1.0). For example, 0.1 allows zoom from 0.9 to 1.1. Default: 0.1.

- `stab` - Stabilization factor for motion smoothing. Higher values produce smoother motion estimates. Default: 0.5.

- `pixaspect` - Pixel aspect ratio. Use 1.094 for standard PAL, 0.911 for standard NTSC. Default: 1.0.

- `info` - Whether to display motion estimation info for debugging (0/1). Default: 0 (false).

- `show` - Whether to show the estimation window (0/1). Useful for debugging window placement. Default: 0 (false).

- `fields` - Whether the input is field-based video (0/1). For interlaced source, you must separate fields. Default: 0 (false).

- `tff` - Top field first flag for field-based video (0/1). Only used when `fields` is true. Indicates field order.

---

### DepanCompensate

Compensates for global motion (pan, zoom, rotation) estimated by DepanAnalyse or DepanEstimate. Applies geometric transform to compensate camera motion, useful for stabilization preprocessing or motion removal.

The filter uses the motion data clip to apply the appropriate transformation to each frame.

#### Arguments

- `clip` - Source video clip to be compensated.

- `data` - Motion data clip produced by DepanAnalyse or DepanEstimate.

- `offset` - Time offset for compensation as a percentage of frame interval. Allows compensating for motion at slightly different time positions. Default: 0.0.

- `subpixel` - Subpixel accuracy for compensation (0/1). When enabled, uses subpixel precision for smoother results. Default: 1 (true).

- `pixaspect` - Pixel aspect ratio. Should match the value used during motion estimation. Default: 1.0.

- `matchfields` - Match fields mode for interlaced video (0/1). When enabled, compensates for field differences. Default: 0 (false).

- `mirror` - Mirror mode for filling borders after transform (0-255). Determines how to fill areas that become visible after geometric transformation. Higher values specify larger mirror margins. Default: 0.

- `blur` - Blur amount for edge smoothing (0-255). Applies blur to reduce artifacts at transform boundaries. Default: 0.

- `info` - Whether to display compensation info for debugging (0/1). Default: 0 (false).

- `fields` - Whether the input is field-based video (0/1). Default: 0 (false).

- `tff` - Top field first flag for field-based video (0/1). Only used when `fields` is true. Indicates field order.

---

### DepanStabilise

Stabilizes video by smoothing global motion over time. Uses motion data from DepanAnalyse or DepanEstimate to remove unwanted camera shake while preserving intentional camera movements.

The filter applies temporal smoothing to motion parameters, limiting maximum corrections to prevent over-stabilization artifacts. It can add zoom to fill borders that become visible after stabilization.

#### Arguments

- `clip` - Source video clip to be stabilized.

- `data` - Motion data clip produced by DepanAnalyse or DepanEstimate.

- `cutoff` - Cutoff frequency for motion smoothing in Hz. Lower values result in smoother motion (more aggressive stabilization). Default: 1.0.

- `damping` - Damping factor for motion smoothing. Higher values reduce oscillation but may increase lag. Default: 0.9.

- `initzoom` - Initial zoom factor to hide borders (e.g., 1.05 for 5% zoom). Default: 1.0 (no zoom).

- `addzoom` - Whether to add dynamic zoom to completely fill the frame (0/1). When enabled, automatically adjusts zoom to hide all border areas. Default: 0 (false).

- `prev` - Number of previous frames to consider for motion smoothing. Default: 3.

- `next` - Number of next frames to consider for motion smoothing. Default: 3.

- `mirror` - Mirror mode for filling borders (0-255). Determines how to fill areas that become visible after stabilization. Default: 0.

- `blur` - Blur amount for edge smoothing (0-255). Default: 0.

- `dxmax` - Maximum horizontal correction in pixels. Limits how much the filter can shift the frame horizontally. Default: 60.0.

- `dymax` - Maximum vertical correction in pixels. Default: 40.0.

- `zoommax` - Maximum additional zoom factor allowed. Combined with `initzoom`, this limits total zoom. Default: 0.1.

- `rotmax` - Maximum rotation correction in degrees. Default: 3.0.

- `subpixel` - Subpixel accuracy for stabilization (0/1). Default: 1 (true).

- `pixaspect` - Pixel aspect ratio. Should match the value used during motion estimation. Default: 1.0.

- `fitlast` - Whether to fit the last frame exactly (0/1). When enabled, ensures the last frame has no correction applied. Default: 0 (false).

- `tzoom` - Time constant for zoom adaptation in seconds. Controls how quickly dynamic zoom adjusts. Default: 0.5.

- `info` - Whether to display stabilization info for debugging (0/1). Default: 0 (false).

- `method` - Stabilization method:
  - 0: Frequency domain filtering (default).
  - 1: Time domain filtering.

- `fields` - Whether the input is field-based video (0/1). For interlaced source, you must separate fields before processing and weave after. Default: 0 (false).
