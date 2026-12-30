//! ASH CPU block conversion: no filesystem, allocation, or GPU dependencies.
pub type Vertex = [f32; 9];
pub type Uv = [f32; 3];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    Ash1,
    Ash2,
}
impl Layout {
    pub fn stride(self) -> usize {
        match self {
            Self::Ash1 => 36,
            Self::Ash2 => 48,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    Rust,
    Nasm,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    Length,
    NonFinite,
}
/// The output is valid only on Ok. On nonfinite input discard partial output.
pub fn decode(
    layout: Layout,
    bytes: &[u8],
    vertices: &mut [Vertex],
    uv: Option<&mut [Uv]>,
    requested: Backend,
) -> Result<Backend, DecodeError> {
    if vertices.len().checked_mul(layout.stride()) != Some(bytes.len())
        || match (layout, uv.as_ref()) {
            (Layout::Ash1, None) => false,
            (Layout::Ash2, Some(u)) => u.len() != vertices.len(),
            _ => true,
        }
    {
        return Err(DecodeError::Length);
    }
    #[cfg(plusd_nasm_ash2_win64)]
    if layout == Layout::Ash2 && requested == Backend::Nasm && crate::ffi::available() {
        let u = uv.ok_or(DecodeError::Length)?;
        return crate::ffi::decode_ash2(bytes, vertices, u).map(|()| Backend::Nasm);
    }
    let _ = requested;
    match layout {
        Layout::Ash1 => {
            for (b, v) in bytes.as_chunks::<36>().0.iter().zip(vertices) {
                let row: [f32; 9] = std::array::from_fn(|i| {
                    f32::from_le_bytes(b[4 * i..4 * i + 4].try_into().unwrap())
                });
                if row.iter().any(|x| !x.is_finite()) {
                    return Err(DecodeError::NonFinite);
                }
                *v = row;
            }
        }
        Layout::Ash2 => {
            let u = uv.ok_or(DecodeError::Length)?;
            for ((b, v), u) in bytes.as_chunks::<48>().0.iter().zip(vertices).zip(u) {
                let row: [f32; 12] = std::array::from_fn(|i| {
                    f32::from_le_bytes(b[4 * i..4 * i + 4].try_into().unwrap())
                });
                if row.iter().any(|x| !x.is_finite()) {
                    return Err(DecodeError::NonFinite);
                }
                v.copy_from_slice(&row[..9]);
                u.copy_from_slice(&row[9..]);
            }
        }
    }
    Ok(Backend::Rust)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_bits_and_tails() {
        let row = [
            -0.0f32,
            1.,
            -2.,
            f32::from_bits(1),
            3.,
            4.,
            5.,
            6.,
            7.,
            0.1,
            -0.,
            1.,
        ];
        for n in [0, 1, 2, 3, 7, 31, 32, 33, 257] {
            let raw = (0..n)
                .flat_map(|_| row.into_iter().flat_map(f32::to_le_bytes))
                .collect::<Vec<_>>();
            let mut a = vec![[0.; 9]; n + 2];
            let mut b = a.clone();
            let mut au = vec![[0.; 3]; n + 2];
            let mut bu = au.clone();
            a[0] = [42.; 9];
            b[0] = [42.; 9];
            a[n + 1] = [43.; 9];
            b[n + 1] = [43.; 9];
            au[0] = [42.; 3];
            bu[0] = [42.; 3];
            au[n + 1] = [43.; 3];
            bu[n + 1] = [43.; 3];
            decode(
                Layout::Ash2,
                &raw,
                &mut a[1..n + 1],
                Some(&mut au[1..n + 1]),
                Backend::Rust,
            )
            .unwrap();
            decode(
                Layout::Ash2,
                &raw,
                &mut b[1..n + 1],
                Some(&mut bu[1..n + 1]),
                Backend::Nasm,
            )
            .unwrap();
            assert_eq!(
                a.iter().flatten().map(|x| x.to_bits()).collect::<Vec<_>>(),
                b.iter().flatten().map(|x| x.to_bits()).collect::<Vec<_>>()
            );
            assert_eq!(
                au.iter().flatten().map(|x| x.to_bits()).collect::<Vec<_>>(),
                bu.iter().flatten().map(|x| x.to_bits()).collect::<Vec<_>>()
            );
            assert_eq!(b[0], [42.; 9]);
            assert_eq!(b[n + 1], [43.; 9]);
            assert_eq!(bu[0], [42.; 3]);
            assert_eq!(bu[n + 1], [43.; 3]);
        }
    }
    #[test]
    fn rejects_all_nonfinite_components() {
        for i in 0..12 {
            for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
                let mut raw = [0u8; 48];
                raw[i * 4..i * 4 + 4].copy_from_slice(&value.to_le_bytes());
                for mode in [Backend::Rust, Backend::Nasm] {
                    assert_eq!(
                        decode(
                            Layout::Ash2,
                            &raw,
                            &mut [[0.; 9]],
                            Some(&mut [[0.; 3]]),
                            mode
                        ),
                        Err(DecodeError::NonFinite)
                    );
                }
            }
        }
    }
    #[test]
    fn lengths_and_ash1() {
        assert_eq!(
            decode(
                Layout::Ash2,
                &[0; 47],
                &mut [[0.; 9]],
                Some(&mut [[0.; 3]]),
                Backend::Nasm
            ),
            Err(DecodeError::Length)
        );
        assert_eq!(
            decode(Layout::Ash2, &[0; 48], &mut [[0.; 9]], None, Backend::Nasm),
            Err(DecodeError::Length)
        );
        assert_eq!(
            decode(Layout::Ash1, &[0; 36], &mut [[0.; 9]], None, Backend::Nasm),
            Ok(Backend::Rust)
        );
    }
}
