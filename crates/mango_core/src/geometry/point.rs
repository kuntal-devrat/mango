//! 2D Point type with f32 coordinates and vector arithmetic.

use std::fmt;
use std::ops::{Add, AddAssign, Div, DivAssign, Mul, MulAssign, Neg, Sub, SubAssign};

use super::size::Size;

/// A 2D point with `f32` coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct Point {
    /// X coordinate.
    pub x: f32,
    /// Y coordinate.
    pub y: f32,
}

impl Point {
    /// The origin point `(0, 0)`.
    pub const ZERO: Point = Point { x: 0.0, y: 0.0 };

    /// Creates a new point.
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    /// Creates a new point with both coordinates set to `val`.
    pub const fn splat(val: f32) -> Self {
        Self { x: val, y: val }
    }

    /// Returns `true` if both coordinates are finite numbers (not NaN or infinite).
    #[inline]
    pub fn is_finite(&self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }

    /// Euclidean distance to another point.
    #[inline]
    pub fn distance(&self, other: Point) -> f32 {
        ((self.x - other.x).powi(2) + (self.y - other.y).powi(2)).sqrt()
    }

    /// Squared Euclidean distance to another point (avoids square root).
    #[inline]
    pub fn distance_squared(&self, other: Point) -> f32 {
        (self.x - other.x).powi(2) + (self.y - other.y).powi(2)
    }

    /// Linearly interpolates between `self` and `other` by parameter `t`.
    #[inline]
    pub fn lerp(&self, other: Point, t: f32) -> Point {
        Point::new(
            self.x + (other.x - self.x) * t,
            self.y + (other.y - self.y) * t,
        )
    }

    /// Returns a new point whose coordinates are the minimum of `self` and `other`.
    #[inline]
    pub fn min(&self, other: Point) -> Point {
        Point::new(self.x.min(other.x), self.y.min(other.y))
    }

    /// Returns a new point whose coordinates are the maximum of `self` and `other`.
    #[inline]
    pub fn max(&self, other: Point) -> Point {
        Point::new(self.x.max(other.x), self.y.max(other.y))
    }

    /// Clamps this point between `min` and `max` bounds.
    #[inline]
    pub fn clamp(&self, min: Point, max: Point) -> Point {
        Point::new(self.x.clamp(min.x, max.x), self.y.clamp(min.y, max.y))
    }

    /// Returns a point with coordinates floored to whole numbers.
    #[inline]
    pub fn floor(&self) -> Point {
        Point::new(self.x.floor(), self.y.floor())
    }

    /// Returns a point with coordinates ceiling-rounded to whole numbers.
    #[inline]
    pub fn ceil(&self) -> Point {
        Point::new(self.x.ceil(), self.y.ceil())
    }

    /// Returns a point with coordinates rounded to the nearest integer.
    #[inline]
    pub fn round(&self) -> Point {
        Point::new(self.x.round(), self.y.round())
    }

    /// Returns a point with absolute values of coordinates.
    #[inline]
    pub fn abs(&self) -> Point {
        Point::new(self.x.abs(), self.y.abs())
    }

    /// Converts this point into a `Size` with `width = x` and `height = y`.
    #[inline]
    pub fn to_size(&self) -> Size {
        Size::new(self.x, self.y)
    }

    /// Returns `[x, y]` as a float array.
    #[inline]
    pub const fn to_array(&self) -> [f32; 2] {
        [self.x, self.y]
    }

    /// Creates a point from an `[x, y]` float array.
    #[inline]
    pub const fn from_array(arr: [f32; 2]) -> Self {
        Self {
            x: arr[0],
            y: arr[1],
        }
    }
}

impl Neg for Point {
    type Output = Point;
    #[inline]
    fn neg(self) -> Point {
        Point::new(-self.x, -self.y)
    }
}

impl Add<Point> for Point {
    type Output = Point;
    #[inline]
    fn add(self, rhs: Point) -> Point {
        Point::new(self.x + rhs.x, self.y + rhs.y)
    }
}

impl AddAssign<Point> for Point {
    #[inline]
    fn add_assign(&mut self, rhs: Point) {
        self.x += rhs.x;
        self.y += rhs.y;
    }
}

impl Sub<Point> for Point {
    type Output = Point;
    #[inline]
    fn sub(self, rhs: Point) -> Point {
        Point::new(self.x - rhs.x, self.y - rhs.y)
    }
}

impl SubAssign<Point> for Point {
    #[inline]
    fn sub_assign(&mut self, rhs: Point) {
        self.x -= rhs.x;
        self.y -= rhs.y;
    }
}

impl Add<Size> for Point {
    type Output = Point;
    #[inline]
    fn add(self, rhs: Size) -> Point {
        Point::new(self.x + rhs.width, self.y + rhs.height)
    }
}

impl AddAssign<Size> for Point {
    #[inline]
    fn add_assign(&mut self, rhs: Size) {
        self.x += rhs.width;
        self.y += rhs.height;
    }
}

impl Sub<Size> for Point {
    type Output = Point;
    #[inline]
    fn sub(self, rhs: Size) -> Point {
        Point::new(self.x - rhs.width, self.y - rhs.height)
    }
}

impl SubAssign<Size> for Point {
    #[inline]
    fn sub_assign(&mut self, rhs: Size) {
        self.x -= rhs.width;
        self.y -= rhs.height;
    }
}

impl Mul<f32> for Point {
    type Output = Point;
    #[inline]
    fn mul(self, rhs: f32) -> Point {
        Point::new(self.x * rhs, self.y * rhs)
    }
}

impl Mul<Point> for f32 {
    type Output = Point;
    #[inline]
    fn mul(self, rhs: Point) -> Point {
        Point::new(self * rhs.x, self * rhs.y)
    }
}

impl MulAssign<f32> for Point {
    #[inline]
    fn mul_assign(&mut self, rhs: f32) {
        self.x *= rhs;
        self.y *= rhs;
    }
}

impl Div<f32> for Point {
    type Output = Point;
    #[inline]
    fn div(self, rhs: f32) -> Point {
        Point::new(self.x / rhs, self.y / rhs)
    }
}

impl DivAssign<f32> for Point {
    #[inline]
    fn div_assign(&mut self, rhs: f32) {
        self.x /= rhs;
        self.y /= rhs;
    }
}

impl From<(f32, f32)> for Point {
    #[inline]
    fn from((x, y): (f32, f32)) -> Self {
        Self::new(x, y)
    }
}

impl From<Point> for (f32, f32) {
    #[inline]
    fn from(p: Point) -> Self {
        (p.x, p.y)
    }
}

impl From<[f32; 2]> for Point {
    #[inline]
    fn from(arr: [f32; 2]) -> Self {
        Self::from_array(arr)
    }
}

impl From<Point> for [f32; 2] {
    #[inline]
    fn from(p: Point) -> Self {
        p.to_array()
    }
}

impl fmt::Display for Point {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({}, {})", self.x, self.y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_point_arithmetic_and_methods() {
        let p1 = Point::new(10.0, 20.0);
        let p2 = Point::new(5.0, 8.0);
        let s = Size::new(2.0, 3.0);

        assert_eq!(p1 + p2, Point::new(15.0, 28.0));
        assert_eq!(p1 - p2, Point::new(5.0, 12.0));
        assert_eq!(p1 + s, Point::new(12.0, 23.0));
        assert_eq!(p1 - s, Point::new(8.0, 17.0));
        assert_eq!(p1 * 2.0, Point::new(20.0, 40.0));
        assert_eq!(p1 / 2.0, Point::new(5.0, 10.0));
        assert_eq!(-p1, Point::new(-10.0, -20.0));
        assert_eq!(p1.distance(Point::new(13.0, 24.0)), 5.0);
        assert_eq!(p1.distance_squared(Point::new(13.0, 24.0)), 25.0);
        assert_eq!(
            Point::ZERO.lerp(Point::new(10.0, 20.0), 0.5),
            Point::new(5.0, 10.0)
        );
        assert!(p1.is_finite());

        // Min/max/clamp/floor/ceil/round/abs
        let pf = Point::new(10.4, -20.7);
        assert_eq!(pf.floor(), Point::new(10.0, -21.0));
        assert_eq!(pf.ceil(), Point::new(11.0, -20.0));
        assert_eq!(pf.round(), Point::new(10.0, -21.0));
        assert_eq!(pf.abs(), Point::new(10.4, 20.7));
        assert_eq!(Point::splat(5.0), Point::new(5.0, 5.0));

        let tuple: (f32, f32) = p1.into();
        assert_eq!(tuple, (10.0, 20.0));
        let arr: [f32; 2] = p1.into();
        assert_eq!(arr, [10.0, 20.0]);

        let json = serde_json::to_string(&p1).unwrap();
        let de: Point = serde_json::from_str(&json).unwrap();
        assert_eq!(de, p1);
    }
}
