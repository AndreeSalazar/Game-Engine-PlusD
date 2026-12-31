//! Explicit scale QA depth probe, never used to drive rendering.
use super::{Error, Present};
impl<W> Present<W> {
    pub fn world_scale_depth_probe(&self) -> Result<(f32, usize), Error> {
        if std::env::var("PLUSD_LVC_KILO_QA").as_deref() != Ok("1") {
            return Err(Error::Unsupported("scale depth diagnostic only"));
        }
        let t = self
            .terrain
            .as_ref()
            .ok_or(Error::Unsupported("scale terrain"))?;
        let [width, height] = self.extent();
        if width < 32 || height < 32 {
            return Err(Error::Unsupported("scale zero extent"));
        }
        self.sync.wait()?;
        t.frame.previous_geometry.read_geometry_depth(
            t.memory,
            &self.pool,
            self.queue,
            [width / 2 - 16, height / 2 - 16],
        )
    }
}
