//! Lossless float formatting for text data files.
//!
//! `{:.2}` alone rounds values such as `0.00003` to `0.00`, which changes
//! game behaviour when a file is saved. [`F`] keeps the requested precision
//! as the usual style, but falls back to the shortest exact representation
//! whenever that precision would change the value.

use std::fmt;

/// Formats a float with the requested precision as a minimum, never losing value.
pub struct F<T>(pub T);

fn pad(f: &mut fmt::Formatter<'_>, s: &str) -> fmt::Result {
    let w = f.width().unwrap_or(0);
    match f.align() {
        Some(fmt::Alignment::Left) => write!(f, "{s:<w$}"),
        Some(fmt::Alignment::Center) => write!(f, "{s:^w$}"),
        _ => write!(f, "{s:>w$}"),
    }
}

macro_rules! impl_f {
    ($t:ty) => {
        impl fmt::Display for F<$t> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                let v = self.0;
                let s = match f.precision() {
                    Some(p) => {
                        let fixed = format!("{v:.p$}");
                        if fixed.parse::<$t>().ok() == Some(v) {
                            fixed
                        } else {
                            let short = format!("{v}");
                            if short.contains('.') { short } else { format!("{short}.0") }
                        }
                    }
                    None => format!("{v}"),
                };
                pad(f, &s)
            }
        }
    };
}
impl_f!(f32);
impl_f!(f64);

#[cfg(test)]
mod tests {
    use super::F;

    #[test]
    fn keeps_style_when_exact_and_value_when_not() {
        assert_eq!(format!("{:.2}", F(1.5f32)), "1.50");
        assert_eq!(format!("{:.2}", F(0.00003f32)), "0.00003");
        assert_eq!(format!("{:.1}", F(0.05f32)), "0.05");
        assert_eq!(format!("{:.3}", F(0.9985f32)), "0.9985");
        assert_eq!(format!("{:>8.1}", F(1200.0f32)), "  1200.0");
        assert_eq!(format!("{:<5.1}", F(2.0f32)), "2.0  ");
    }
}
