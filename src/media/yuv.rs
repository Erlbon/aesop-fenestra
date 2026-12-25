pub(super) struct YuvPlane<'a, T> {
    pub(super) samples: &'a [T],
    pub(super) stride: usize,
}

#[derive(Clone, Copy)]
pub(super) struct YuvFormat {
    pub(super) width: usize,
    pub(super) height: usize,
    pub(super) bit_depth: u32,
    pub(super) full_range: bool,
    pub(super) kr: f64,
    pub(super) kb: f64,
}

const FRACTION_BITS: u32 = 13;

struct Coefficients {
    luma: i32,
    luma_offset: i32,
    chroma_offset: i32,
    red_v: i32,
    green_u: i32,
    green_v: i32,
    blue_u: i32,
    shift: u32,
}

impl Coefficients {
    fn new(format: &YuvFormat) -> Self {
        let scale = f64::from(1u32 << FRACTION_BITS);
        let (luma_gain, chroma_gain) = if format.full_range {
            (1.0, 1.0)
        } else {
            (255.0 / 219.0, 255.0 / 224.0)
        };
        let kg = 1.0 - format.kr - format.kb;
        let red_v = 2.0 * (1.0 - format.kr) * chroma_gain;
        let blue_u = 2.0 * (1.0 - format.kb) * chroma_gain;
        let extra_bits = format.bit_depth - 8;
        Self {
            luma: (luma_gain * scale).round() as i32,
            luma_offset: if format.full_range {
                0
            } else {
                16 << extra_bits
            },
            chroma_offset: 128 << extra_bits,
            red_v: (red_v * scale).round() as i32,
            green_u: (blue_u * format.kb / kg * scale).round() as i32,
            green_v: (red_v * format.kr / kg * scale).round() as i32,
            blue_u: (blue_u * scale).round() as i32,
            shift: FRACTION_BITS + extra_bits,
        }
    }
}

pub(super) fn yuv420_to_rgba<T: Copy + Into<i32> + Sync>(
    [y_plane, u_plane, v_plane]: [YuvPlane<'_, T>; 3],
    format: YuvFormat,
    halved: bool,
) -> Vec<u8> {
    const BANDS: usize = 4;
    let coefficients = Coefficients::new(&format);
    let (width, height) = if halved {
        (format.width / 2, format.height / 2)
    } else {
        (format.width, format.height)
    };
    let row_bytes = width * 4;
    let mut rgba = vec![255u8; row_bytes * height];
    let band_rows = height.div_ceil(BANDS).max(1);
    std::thread::scope(|scope| {
        for (band, out) in rgba.chunks_mut(band_rows * row_bytes).enumerate() {
            let (y_plane, u_plane, v_plane) = (&y_plane, &u_plane, &v_plane);
            let coefficients = &coefficients;
            scope.spawn(move || {
                for (offset, out_row) in out.chunks_exact_mut(row_bytes).enumerate() {
                    let row = band * band_rows + offset;
                    let (luma_row, chroma_row) = if halved {
                        (row * 2, row)
                    } else {
                        (row, row / 2)
                    };
                    let chroma_width = format.width.div_ceil(2);
                    let luma = |row: usize| {
                        let start = row * y_plane.stride;
                        &y_plane.samples[start..start + format.width]
                    };
                    let chroma = |plane: &YuvPlane<'_, T>| {
                        let start = chroma_row * plane.stride;
                        start..start + chroma_width
                    };
                    let u_row = &u_plane.samples[chroma(u_plane)];
                    let v_row = &v_plane.samples[chroma(v_plane)];
                    if halved {
                        let luma_rows = [luma(luma_row), luma(luma_row + 1)];
                        convert_halved_row(luma_rows, u_row, v_row, out_row, coefficients);
                    } else {
                        convert_row(luma(luma_row), u_row, v_row, out_row, coefficients);
                    }
                }
            });
        }
    });
    rgba
}

fn convert_row<T: Copy + Into<i32>>(
    y_row: &[T],
    u_row: &[T],
    v_row: &[T],
    out: &mut [u8],
    c: &Coefficients,
) {
    let round = 1 << (c.shift - 1);
    for (((luma, u), v), pixels) in y_row.chunks(2).zip(u_row).zip(v_row).zip(out.chunks_mut(8)) {
        let u = (*u).into() - c.chroma_offset;
        let v = (*v).into() - c.chroma_offset;
        let red = c.red_v * v + round;
        let green = round - c.green_u * u - c.green_v * v;
        let blue = c.blue_u * u + round;
        for (y, pixel) in luma.iter().zip(pixels.chunks_exact_mut(4)) {
            let y = ((*y).into() - c.luma_offset) * c.luma;
            pixel[0] = ((y + red) >> c.shift).clamp(0, 255) as u8;
            pixel[1] = ((y + green) >> c.shift).clamp(0, 255) as u8;
            pixel[2] = ((y + blue) >> c.shift).clamp(0, 255) as u8;
        }
    }
}

fn convert_halved_row<T: Copy + Into<i32>>(
    [upper, lower]: [&[T]; 2],
    u_row: &[T],
    v_row: &[T],
    out: &mut [u8],
    c: &Coefficients,
) {
    let round = 1 << (c.shift - 1);
    let luma = upper.chunks_exact(2).zip(lower.chunks_exact(2));
    for (((luma, u), v), pixel) in luma.zip(u_row).zip(v_row).zip(out.chunks_exact_mut(4)) {
        let (upper, lower) = luma;
        let sum: i32 = upper[0].into() + upper[1].into() + lower[0].into() + lower[1].into();
        let y = ((sum + 2) / 4 - c.luma_offset) * c.luma + round;
        let u = (*u).into() - c.chroma_offset;
        let v = (*v).into() - c.chroma_offset;
        pixel[0] = ((y + c.red_v * v) >> c.shift).clamp(0, 255) as u8;
        pixel[1] = ((y - c.green_u * u - c.green_v * v) >> c.shift).clamp(0, 255) as u8;
        pixel[2] = ((y + c.blue_u * u) >> c.shift).clamp(0, 255) as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_halved_frame_averages_each_block_of_four_pixels() {
        let luma: [u8; 8] = [0, 40, 200, 200, 80, 120, 200, 200];
        let format = YuvFormat {
            width: 4,
            height: 2,
            bit_depth: 8,
            full_range: true,
            kr: 0.2126,
            kb: 0.0722,
        };
        let plane = |samples, stride| YuvPlane { samples, stride };
        let rgba = yuv420_to_rgba(
            [plane(&luma, 4), plane(&[128; 2], 2), plane(&[128; 2], 2)],
            format,
            true,
        );
        assert_eq!(rgba, [60, 60, 60, 255, 200, 200, 200, 255]);
    }

    fn convert<T: Copy + Into<i32> + Sync>(yuv: [T; 3], bit_depth: u32) -> Vec<u8> {
        let [y, u, v] = yuv;
        let format = YuvFormat {
            width: 3,
            height: 3,
            bit_depth,
            full_range: false,
            kr: 0.2126,
            kb: 0.0722,
        };
        let (luma, u, v) = ([y; 12], [u; 6], [v; 6]);
        yuv420_to_rgba(
            [
                YuvPlane {
                    samples: &luma,
                    stride: 4,
                },
                YuvPlane {
                    samples: &u,
                    stride: 3,
                },
                YuvPlane {
                    samples: &v,
                    stride: 3,
                },
            ],
            format,
            false,
        )
    }

    fn assert_solid(rgba: &[u8], expected: [u8; 3]) {
        assert_eq!(rgba.len(), 3 * 3 * 4);
        for pixel in rgba.chunks_exact(4) {
            for (actual, expected) in pixel.iter().zip(expected) {
                assert!(
                    actual.abs_diff(expected) <= 1,
                    "{pixel:?} is not {expected:?}"
                );
            }
            assert_eq!(pixel[3], 255);
        }
    }

    #[test]
    fn bt709_limited_range_primaries_convert_at_odd_sizes_in_8_and_10_bits() {
        for (yuv, rgb) in [
            ([16, 128, 128], [0, 0, 0]),
            ([235, 128, 128], [255, 255, 255]),
            ([63, 102, 240], [255, 0, 0]),
            ([173, 42, 26], [0, 255, 0]),
            ([32, 240, 118], [0, 0, 255]),
        ] {
            assert_solid(&convert(yuv.map(|value: u8| value), 8), rgb);
            assert_solid(
                &convert(yuv.map(|value: u8| u16::from(value) << 2), 10),
                rgb,
            );
        }
    }
}
