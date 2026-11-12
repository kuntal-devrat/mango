//! Corner radii for rectangles (e.g. CSS `border-radius`).

use std::fmt;
use std::ops::{Add, AddAssign, Div, DivAssign, Mul, MulAssign, Sub, SubAssign};

/// Corner radii for rectangles (e.g. CSS `border-radius`).
///
/// Follows clockwise order starting from top-left: `[top_left, top_right, bottom_right, bottom_left]`.
#[derive(Debug, Clone, Copy, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct CornerRadii {
    /// Top-left corner radius.
    pub top_left: f32,
    /// Top-right corner radius.
    pub top_right: f32,
    /// Bottom-right corner radius.
    pub bottom_right: f32,
    /// Bottom-left corner radius.
    pub bottom_left: f32,
}

impl CornerRadii {
    /// Zero corner radii (sharp corners).
    pub const ZERO: CornerRadii = CornerRadii {
        top_left: 0.0,
        top_right: 0.0,
        bottom_right: 0.0,
        bottom_left: 0.0,
    };

    /// Creates uniform corner radii where all four corners have the same radius.
    pub const fn all(radius: f32) -> Self {
        Self {
            top_left: radius,
            top_right: radius,
            bottom_right: radius,
            bottom_left: radius,
        }
    }

    /// Creates corner radii with individual values for each corner.
    pub const fn new(top_left: f32, top_right: f32, bottom_right: f32, bottom_left: f32) -> Self {
        Self {
            top_left,
            top_right,
            bottom_right,
            bottom_left,
        }
    }

    /// Returns `true` if all four corner radii are zero.
    #[inline]
    pub fn is_zero(&self) -> bool {
        self.top_left == 0.0
            && self.top_right == 0.0
            && self.bottom_right == 0.0
            && self.bottom_left == 0.0
    }

    /// Returns `true` if all four corner radii are equal.
    #[inline]
    pub fn is_uniform(&self) -> bool {
        self.top_left == self.top_right
            && self.top_right == self.bottom_right
            && self.bottom_right == self.bottom_left
    }

    /// Returns `true` if all corner radii are finite numbers (not NaN or infinite).
    #[inline]
    pub fn is_finite(&self) -> bool {
        self.top_left.is_finite()
            && self.top_right.is_finite()
            && self.bottom_right.is_finite()
            && self.bottom_left.is_finite()
    }

    /// Returns an array of the four corner radii: `[top_left, top_right, bottom_right, bottom_left]`.
    #[inline]
    pub const fn to_array(&self) -> [f32; 4] {
        [
            self.top_left,
            self.top_right,
            self.bottom_right,
            self.bottom_left,
        ]
    }

    /// Creates corner radii from a `[top_left, top_right, bottom_right, bottom_left]` float array.
    #[inline]
    pub const fn from_array(arr: [f32; 4]) -> Self {
        Self::new(arr[0], arr[1], arr[2], arr[3])
    }

    /// Maximum radius among all four corners.
    #[inline]
    pub fn max_radius(&self) -> f32 {
        self.top_left
            .max(self.top_right)
            .max(self.bottom_right)
            .max(self.bottom_left)
    }

    /// Linearly interpolates between `self` and `other` by parameter `t`.
    pub fn lerp(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self::new(
            self.top_left + (other.top_left - self.top_left) * t,
            self.top_right + (other.top_right - self.top_right) * t,
            self.bottom_right + (other.bottom_right - self.bottom_right) * t,
            self.bottom_left + (other.bottom_left - self.bottom_left) * t,
        )
    }

    /// Returns corner radii with components floored to whole numbers.
    #[inline]
    pub fn floor(&self) -> Self {
        Self::new(
            self.top_left.floor(),
            self.top_right.floor(),
            self.bottom_right.floor(),
            self.bottom_left.floor(),
        )
    }

    /// Returns corner radii with components ceiling-rounded to whole numbers.
    #[inline]
    pub fn ceil(&self) -> Self {
        Self::new(
            self.top_left.ceil(),
            self.top_right.ceil(),
            self.bottom_right.ceil(),
            self.bottom_left.ceil(),
        )
    }

    /// Returns corner radii with components rounded to the nearest integer.
    #[inline]
    pub fn round(&self) -> Self {
        Self::new(
            self.top_left.round(),
            self.top_right.round(),
            self.bottom_right.round(),
            self.bottom_left.round(),
        )
    }

    /// Alias for [`round`](Self::round).
    #[inline]
    pub fn pixel_snapped(&self) -> Self {
        self.round()
    }

    /// Scales all corner radii proportionally so that adjacent radii fit within the given `width` and `height`.
    pub fn constrain(&self, width: f32, height: f32) -> Self {
        let top = self.top_left + self.top_right;
        let right = self.top_right + self.bottom_right;
        let bottom = self.bottom_right + self.bottom_left;
        let left = self.bottom_left + self.top_left;

        let mut factor = 1.0f32;
        if top > width && width > 0.0 {
            factor = factor.min(width / top);
        }
        if bottom > width && width > 0.0 {
            factor = factor.min(width / bottom);
        }
        if right > height && height > 0.0 {
            factor = factor.min(height / right);
        }
        if left > height && height > 0.0 {
            factor = factor.min(height / left);
        }

        if factor < 1.0 { *self * factor } else { *self }
    }
}

impl Add for CornerRadii {
    type Output = Self;
    #[inline]
    fn add(self, rhs: Self) -> Self {
        Self::new(
            self.top_left + rhs.top_left,
            self.top_right + rhs.top_right,
            self.bottom_right + rhs.bottom_right,
            self.bottom_left + rhs.bottom_left,
        )
    }
}

impl AddAssign for CornerRadii {
    #[inline]
    fn add_assign(&mut self, rhs: Self) {
        self.top_left += rhs.top_left;
        self.top_right += rhs.top_right;
        self.bottom_right += rhs.bottom_right;
        self.bottom_left += rhs.bottom_left;
    }
}

impl Sub for CornerRadii {
    type Output = Self;
    #[inline]
    fn sub(self, rhs: Self) -> Self {
        Self::new(
            (self.top_left - rhs.top_left).max(0.0),
            (self.top_right - rhs.top_right).max(0.0),
            (self.bottom_right - rhs.bottom_right).max(0.0),
            (self.bottom_left - rhs.bottom_left).max(0.0),
        )
    }
}

impl SubAssign for CornerRadii {
    #[inline]
    fn sub_assign(&mut self, rhs: Self) {
        self.top_left = (self.top_left - rhs.top_left).max(0.0);
        self.top_right = (self.top_right - rhs.top_right).max(0.0);
        self.bottom_right = (self.bottom_right - rhs.bottom_right).max(0.0);
        self.bottom_left = (self.bottom_left - rhs.bottom_left).max(0.0);
    }
}

impl Mul<f32> for CornerRadii {
    type Output = CornerRadii;
    #[inline]
    fn mul(self, rhs: f32) -> CornerRadii {
        CornerRadii::new(
            self.top_left * rhs,
            self.top_right * rhs,
            self.bottom_right * rhs,
            self.bottom_left * rhs,
        )
    }
}

impl Mul<CornerRadii> for f32 {
    type Output = CornerRadii;
    #[inline]
    fn mul(self, rhs: CornerRadii) -> CornerRadii {
        CornerRadii::new(
            self * rhs.top_left,
            self * rhs.top_right,
            self * rhs.bottom_right,
            self * rhs.bottom_left,
        )
    }
}

impl MulAssign<f32> for CornerRadii {
    #[inline]
    fn mul_assign(&mut self, rhs: f32) {
        self.top_left *= rhs;
        self.top_right *= rhs;
        self.bottom_right *= rhs;
        self.bottom_left *= rhs;
    }
}

impl Div<f32> for CornerRadii {
    type Output = CornerRadii;
    #[inline]
    fn div(self, rhs: f32) -> CornerRadii {
        CornerRadii::new(
            self.top_left / rhs,
            self.top_right / rhs,
            self.bottom_right / rhs,
            self.bottom_left / rhs,
        )
    }
}

impl DivAssign<f32> for CornerRadii {
    #[inline]
    fn div_assign(&mut self, rhs: f32) {
        self.top_left /= rhs;
        self.top_right /= rhs;
        self.bottom_right /= rhs;
        self.bottom_left /= rhs;
    }
}

impl From<[f32; 4]> for CornerRadii {
    #[inline]
    fn from(arr: [f32; 4]) -> Self {
        Self::from_array(arr)
    }
}

impl From<CornerRadii> for [f32; 4] {
    #[inline]
    fn from(c: CornerRadii) -> Self {
        c.to_array()
    }
}

impl fmt::Display for CornerRadii {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "CornerRadii(tl:{} tr:{} br:{} bl:{})",
            self.top_left, self.top_right, self.bottom_right, self.bottom_left
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_corner_radii() {
        let uniform = CornerRadii::all(5.0);
        assert!(uniform.is_uniform());
        assert_eq!(uniform.to_array(), [5.0, 5.0, 5.0, 5.0]);

        let individual = CornerRadii::new(1.0, 2.0, 3.0, 4.0);
        assert!(!individual.is_uniform());
        assert!(!individual.is_zero());
        assert_eq!(individual * 2.0, CornerRadii::new(2.0, 4.0, 6.0, 8.0));
        assert_eq!(2.0 * individual, CornerRadii::new(2.0, 4.0, 6.0, 8.0));

        let sum = uniform + individual;
        assert_eq!(sum, CornerRadii::new(6.0, 7.0, 8.0, 9.0));

        let lerped = CornerRadii::ZERO.lerp(CornerRadii::all(10.0), 0.5);
        assert_eq!(lerped, CornerRadii::all(5.0));

        let arr: [f32; 4] = individual.into();
        assert_eq!(arr, [1.0, 2.0, 3.0, 4.0]);

        let json = serde_json::to_string(&uniform).unwrap();
        let de: CornerRadii = serde_json::from_str(&json).unwrap();
        assert_eq!(de, uniform);
    }
}
