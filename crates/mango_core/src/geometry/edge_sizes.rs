//! Edge sizes for CSS box model (margin, padding, border).

use std::fmt;
use std::ops::{Add, AddAssign, Div, DivAssign, Mul, MulAssign, Sub, SubAssign};

/// Edge sizes for the box model (margin, padding, border).
#[derive(Debug, Clone, Copy, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct EdgeSizes {
    /// Top edge size.
    pub top: f32,
    /// Right edge size.
    pub right: f32,
    /// Bottom edge size.
    pub bottom: f32,
    /// Left edge size.
    pub left: f32,
}

impl EdgeSizes {
    /// All edges set to zero.
    pub const ZERO: EdgeSizes = EdgeSizes {
        top: 0.0,
        right: 0.0,
        bottom: 0.0,
        left: 0.0,
    };

    /// Creates edge sizes with individual values for each side.
    pub const fn new(top: f32, right: f32, bottom: f32, left: f32) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }

    /// Creates uniform edge sizes where all four sides have the same value.
    pub const fn all(value: f32) -> Self {
        Self {
            top: value,
            right: value,
            bottom: value,
            left: value,
        }
    }

    /// Creates symmetric edge sizes: `vertical` for top/bottom, `horizontal` for left/right.
    pub const fn symmetric(vertical: f32, horizontal: f32) -> Self {
        Self {
            top: vertical,
            right: horizontal,
            bottom: vertical,
            left: horizontal,
        }
    }

    /// Sum of the left and right edge sizes.
    #[inline]
    pub fn horizontal(&self) -> f32 {
        self.left + self.right
    }

    /// Sum of the top and bottom edge sizes.
    #[inline]
    pub fn vertical(&self) -> f32 {
        self.top + self.bottom
    }

    /// Returns `true` if all four edge sizes are equal.
    #[inline]
    pub fn is_uniform(&self) -> bool {
        self.top == self.right && self.right == self.bottom && self.bottom == self.left
    }

    /// Returns `true` if all four edge sizes are zero.
    #[inline]
    pub fn is_zero(&self) -> bool {
        self.top == 0.0 && self.right == 0.0 && self.bottom == 0.0 && self.left == 0.0
    }

    /// Returns `true` if all edge sizes are finite numbers.
    #[inline]
    pub fn is_finite(&self) -> bool {
        self.top.is_finite()
            && self.right.is_finite()
            && self.bottom.is_finite()
            && self.left.is_finite()
    }

    /// Returns an `EdgeSizes` with each side set to the maximum of `self` and `other` (e.g. for margin collapsing).
    pub fn max(&self, other: &Self) -> Self {
        Self::new(
            self.top.max(other.top),
            self.right.max(other.right),
            self.bottom.max(other.bottom),
            self.left.max(other.left),
        )
    }

    /// Returns an `EdgeSizes` with each side set to the minimum of `self` and `other`.
    pub fn min(&self, other: &Self) -> Self {
        Self::new(
            self.top.min(other.top),
            self.right.min(other.right),
            self.bottom.min(other.bottom),
            self.left.min(other.left),
        )
    }

    /// Clamps all sides to be at least `min`.
    pub fn clamp_min(&self, min: f32) -> Self {
        Self::new(
            self.top.max(min),
            self.right.max(min),
            self.bottom.max(min),
            self.left.max(min),
        )
    }

    /// Clamps all sides between `min` and `max`.
    pub fn clamp(&self, min: f32, max: f32) -> Self {
        Self::new(
            self.top.clamp(min, max),
            self.right.clamp(min, max),
            self.bottom.clamp(min, max),
            self.left.clamp(min, max),
        )
    }

    /// Returns edge sizes with all components floored to whole numbers.
    #[inline]
    pub fn floor(&self) -> Self {
        Self::new(
            self.top.floor(),
            self.right.floor(),
            self.bottom.floor(),
            self.left.floor(),
        )
    }

    /// Returns edge sizes with all components ceiling-rounded to whole numbers.
    #[inline]
    pub fn ceil(&self) -> Self {
        Self::new(
            self.top.ceil(),
            self.right.ceil(),
            self.bottom.ceil(),
            self.left.ceil(),
        )
    }

    /// Returns edge sizes with all components rounded to the nearest integer.
    #[inline]
    pub fn round(&self) -> Self {
        Self::new(
            self.top.round(),
            self.right.round(),
            self.bottom.round(),
            self.left.round(),
        )
    }

    /// Alias for [`round`](Self::round).
    #[inline]
    pub fn pixel_snapped(&self) -> Self {
        self.round()
    }

    /// Returns `[top, right, bottom, left]` as a float array.
    #[inline]
    pub const fn to_array(&self) -> [f32; 4] {
        [self.top, self.right, self.bottom, self.left]
    }

    /// Creates edge sizes from a `[top, right, bottom, left]` float array.
    #[inline]
    pub const fn from_array(arr: [f32; 4]) -> Self {
        Self::new(arr[0], arr[1], arr[2], arr[3])
    }
}

impl Add for EdgeSizes {
    type Output = Self;
    #[inline]
    fn add(self, rhs: Self) -> Self {
        Self {
            top: self.top + rhs.top,
            right: self.right + rhs.right,
            bottom: self.bottom + rhs.bottom,
            left: self.left + rhs.left,
        }
    }
}

impl AddAssign for EdgeSizes {
    #[inline]
    fn add_assign(&mut self, rhs: Self) {
        self.top += rhs.top;
        self.right += rhs.right;
        self.bottom += rhs.bottom;
        self.left += rhs.left;
    }
}

impl Sub for EdgeSizes {
    type Output = Self;
    #[inline]
    fn sub(self, rhs: Self) -> Self {
        Self {
            top: self.top - rhs.top,
            right: self.right - rhs.right,
            bottom: self.bottom - rhs.bottom,
            left: self.left - rhs.left,
        }
    }
}

impl SubAssign for EdgeSizes {
    #[inline]
    fn sub_assign(&mut self, rhs: Self) {
        self.top -= rhs.top;
        self.right -= rhs.right;
        self.bottom -= rhs.bottom;
        self.left -= rhs.left;
    }
}

impl Mul<f32> for EdgeSizes {
    type Output = EdgeSizes;
    #[inline]
    fn mul(self, rhs: f32) -> EdgeSizes {
        EdgeSizes::new(
            self.top * rhs,
            self.right * rhs,
            self.bottom * rhs,
            self.left * rhs,
        )
    }
}

impl Mul<EdgeSizes> for f32 {
    type Output = EdgeSizes;
    #[inline]
    fn mul(self, rhs: EdgeSizes) -> EdgeSizes {
        EdgeSizes::new(
            self * rhs.top,
            self * rhs.right,
            self * rhs.bottom,
            self * rhs.left,
        )
    }
}

impl Div<f32> for EdgeSizes {
    type Output = EdgeSizes;
    #[inline]
    fn div(self, rhs: f32) -> EdgeSizes {
        EdgeSizes::new(
            self.top / rhs,
            self.right / rhs,
            self.bottom / rhs,
            self.left / rhs,
        )
    }
}

impl MulAssign<f32> for EdgeSizes {
    #[inline]
    fn mul_assign(&mut self, rhs: f32) {
        self.top *= rhs;
        self.right *= rhs;
        self.bottom *= rhs;
        self.left *= rhs;
    }
}

impl DivAssign<f32> for EdgeSizes {
    #[inline]
    fn div_assign(&mut self, rhs: f32) {
        self.top /= rhs;
        self.right /= rhs;
        self.bottom /= rhs;
        self.left /= rhs;
    }
}

impl From<[f32; 4]> for EdgeSizes {
    #[inline]
    fn from(arr: [f32; 4]) -> Self {
        Self::from_array(arr)
    }
}

impl From<EdgeSizes> for [f32; 4] {
    #[inline]
    fn from(e: EdgeSizes) -> Self {
        e.to_array()
    }
}

impl fmt::Display for EdgeSizes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "EdgeSizes(top:{} right:{} bottom:{} left:{})",
            self.top, self.right, self.bottom, self.left
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_edge_sizes() {
        let edges = EdgeSizes::all(10.0);
        assert_eq!(edges.horizontal(), 20.0);
        assert_eq!(edges.vertical(), 20.0);
        assert!(edges.is_uniform());

        let sym = EdgeSizes::symmetric(5.0, 15.0);
        assert_eq!(sym.top, 5.0);
        assert_eq!(sym.bottom, 5.0);
        assert_eq!(sym.left, 15.0);
        assert_eq!(sym.right, 15.0);

        let scaled = edges * 2.0;
        assert_eq!(scaled, EdgeSizes::all(20.0));

        let min_max = edges.min(&sym);
        assert_eq!(min_max, EdgeSizes::new(5.0, 10.0, 5.0, 10.0));

        let clamped = edges.clamp(12.0, 20.0);
        assert_eq!(clamped, EdgeSizes::all(12.0));

        let rounded = EdgeSizes::new(1.2, 2.7, 3.4, 4.8).round();
        assert_eq!(rounded, EdgeSizes::new(1.0, 3.0, 3.0, 5.0));

        let arr: [f32; 4] = edges.into();
        assert_eq!(arr, [10.0, 10.0, 10.0, 10.0]);

        let json = serde_json::to_string(&edges).unwrap();
        let de: EdgeSizes = serde_json::from_str(&json).unwrap();
        assert_eq!(de, edges);
    }
}
