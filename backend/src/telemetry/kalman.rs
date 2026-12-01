/// Constant velocity Kalman filter used on latitude and longitude independently.
///
/// State is `[position_degrees, velocity_degrees_per_second]`. The measurement
/// noise is expressed in metres through `measurement_variance`, which keeps the
/// tuning understandable when GPS accuracy changes between devices.
#[derive(Debug, Clone)]
pub struct Kalman1D {
    position: f64,
    velocity: f64,
    covariance: [[f64; 2]; 2],
    measurement_variance: f64,
    process_variance: f64,
}

impl Kalman1D {
    pub fn new(position: f64, accuracy_m: f64) -> Self {
        let measurement_variance = (accuracy_m.max(1.0) / 111_320.0).powi(2);
        Self {
            position,
            velocity: 0.0,
            covariance: [[measurement_variance, 0.0], [0.0, 1.0]],
            measurement_variance,
            process_variance: 1.2e-9,
        }
    }

    pub fn reset(&mut self, position: f64) {
        self.position = position;
        self.velocity = 0.0;
        self.covariance = [[self.measurement_variance, 0.0], [0.0, 1.0]];
    }

    pub fn predict(&mut self, dt: f64) {
        if dt <= 0.0 {
            return;
        }
        let dt = dt.min(5.0);
        let [p00, p01] = self.covariance[0];
        let [p10, p11] = self.covariance[1];

        self.position += self.velocity * dt;

        let q = self.process_variance;
        self.covariance[0][0] = p00 + dt * (p10 + p01) + dt * dt * p11 + q * dt.powi(3) / 3.0;
        self.covariance[0][1] = p01 + dt * p11 + q * dt * dt / 2.0;
        self.covariance[1][0] = self.covariance[0][1];
        self.covariance[1][1] = p11 + q * dt;
    }

    pub fn update(&mut self, measurement: f64) {
        let p00 = self.covariance[0][0];
        let p01 = self.covariance[0][1];
        let p10 = self.covariance[1][0];
        let p11 = self.covariance[1][1];

        let innovation = measurement - self.position;
        let s = p00 + self.measurement_variance;
        if s <= f64::EPSILON {
            return;
        }

        let k0 = p00 / s;
        let k1 = p10 / s;

        self.position += k0 * innovation;
        self.velocity += k1 * innovation;

        self.covariance[0][0] = (1.0 - k0) * p00;
        self.covariance[0][1] = (1.0 - k0) * p01;
        self.covariance[1][0] = p10 - k1 * p00;
        self.covariance[1][1] = p11 - k1 * p01;
    }

    pub fn position(&self) -> f64 {
        self.position
    }

    pub fn velocity(&self) -> f64 {
        self.velocity
    }
}

#[cfg(test)]
mod tests {
    use super::Kalman1D;

    #[test]
    fn converges_to_stable_position() {
        let mut filter = Kalman1D::new(6.8, 4.0);
        for _ in 0..20 {
            filter.predict(1.0);
            filter.update(6.8002);
        }
        assert!((filter.position() - 6.8002).abs() < 0.0005);
    }

    #[test]
    fn follows_a_line() {
        let mut filter = Kalman1D::new(0.0, 3.0);
        for step in 1..40 {
            filter.predict(1.0);
            filter.update(step as f64 * 0.00001);
        }
        assert!(filter.position() > 0.0002);
    }
}
