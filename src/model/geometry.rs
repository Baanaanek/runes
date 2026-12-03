//! Points and affine transforms.

use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct P {
    pub x: f64,
    pub y: f64,
}

impl P {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    pub fn add(self, o: P) -> P {
        P::new(self.x + o.x, self.y + o.y)
    }

    pub fn sub(self, o: P) -> P {
        P::new(self.x - o.x, self.y - o.y)
    }

    pub fn mul(self, k: f64) -> P {
        P::new(self.x * k, self.y * k)
    }

    pub fn dot(self, o: P) -> f64 {
        self.x * o.x + self.y * o.y
    }

    pub fn len(self) -> f64 {
        self.dot(self).sqrt()
    }

    pub fn dist(self, o: P) -> f64 {
        self.sub(o).len()
    }

    pub fn is_zero(self) -> bool {
        self.x == 0.0 && self.y == 0.0
    }

    pub fn lerp(self, o: P, t: f64) -> P {
        P::new(self.x + (o.x - self.x) * t, self.y + (o.y - self.y) * t)
    }

    pub fn round_to(self, step: f64) -> P {
        if step <= 0.0 {
            return self;
        }
        P::new(
            (self.x / step).round() * step,
            (self.y / step).round() * step,
        )
    }

    /// Angle of the vector in radians, measured from the positive x axis.
    pub fn angle(self) -> f64 {
        self.y.atan2(self.x)
    }

    pub fn rotate(self, radians: f64) -> P {
        let (s, c) = radians.sin_cos();
        P::new(self.x * c - self.y * s, self.x * s + self.y * c)
    }
}

/// 2D affine transform stored row-wise: `x' = a*x + c*y + tx`,
/// `y' = b*x + d*y + ty`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Affine {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub tx: f64,
    pub ty: f64,
}

impl Default for Affine {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Affine {
    pub const IDENTITY: Self = Self {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        tx: 0.0,
        ty: 0.0,
    };

    pub fn translate(x: f64, y: f64) -> Self {
        Self {
            tx: x,
            ty: y,
            ..Self::IDENTITY
        }
    }

    pub fn scale(sx: f64, sy: f64) -> Self {
        Self {
            a: sx,
            d: sy,
            ..Self::IDENTITY
        }
    }

    pub fn apply(self, p: P) -> P {
        P::new(
            self.a * p.x + self.c * p.y + self.tx,
            self.b * p.x + self.d * p.y + self.ty,
        )
    }

    /// Applies the linear part only (used for handle vectors).
    pub fn apply_vec(self, p: P) -> P {
        P::new(self.a * p.x + self.c * p.y, self.b * p.x + self.d * p.y)
    }

    pub fn mul(self, o: Affine) -> Affine {
        Affine {
            a: self.a * o.a + self.c * o.b,
            b: self.b * o.a + self.d * o.b,
            c: self.a * o.c + self.c * o.d,
            d: self.b * o.c + self.d * o.d,
            tx: self.a * o.tx + self.c * o.ty + self.tx,
            ty: self.b * o.tx + self.d * o.ty + self.ty,
        }
    }

    pub fn is_identity(self) -> bool {
        self == Self::IDENTITY
    }
}
