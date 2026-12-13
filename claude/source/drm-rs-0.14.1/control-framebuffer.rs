// EXCERPT ONLY — not a complete/compilable source file.
// Origin: cargo registry drm-0.14.1/src/control/mod.rs
// --- original lines 87-124 ---
/// Error from [`Device::get_planar_framebuffer`]
#[derive(Debug)]
pub enum GetPlanarFramebufferError {
    /// IO error
    Io(io::Error),
    /// Unrecognized fourcc format
    UnrecognizedFourcc(drm_fourcc::UnrecognizedFourcc),
}

impl fmt::Display for GetPlanarFramebufferError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Io(err) => write!(f, "{}", err),
            Self::UnrecognizedFourcc(err) => write!(f, "{}", err),
        }
    }
}

impl error::Error for GetPlanarFramebufferError {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            Self::UnrecognizedFourcc(err) => Some(err),
        }
    }
}

impl From<io::Error> for GetPlanarFramebufferError {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}

impl From<UnrecognizedFourcc> for GetPlanarFramebufferError {
    fn from(err: UnrecognizedFourcc) -> Self {
        Self::UnrecognizedFourcc(err)
    }
}
// --- original lines 279-321 ---
    /// Returns information about a specific framebuffer
    fn get_framebuffer(&self, handle: framebuffer::Handle) -> io::Result<framebuffer::Info> {
        let info = ffi::mode::get_framebuffer(self.as_fd(), handle.into())?;

        let fb = framebuffer::Info {
            handle,
            size: (info.width, info.height),
            pitch: info.pitch,
            bpp: info.bpp,
            depth: info.depth,
            buffer: from_u32(info.handle),
        };

        Ok(fb)
    }

    /// Returns information about a specific framebuffer (with modifiers)
    fn get_planar_framebuffer(
        &self,
        handle: framebuffer::Handle,
    ) -> Result<framebuffer::PlanarInfo, GetPlanarFramebufferError> {
        let info = ffi::mode::get_framebuffer2(self.as_fd(), handle.into())?;

        let pixel_format = DrmFourcc::try_from(info.pixel_format)?;

        let flags = FbCmd2Flags::from_bits_truncate(info.flags);
        let modifier = flags
            .contains(FbCmd2Flags::MODIFIERS)
            .then(|| DrmModifier::from(info.modifier[0]));

        let fb = framebuffer::PlanarInfo {
            handle,
            size: (info.width, info.height),
            pixel_format,
            flags,
            buffers: bytemuck::cast(info.handles),
            pitches: info.pitches,
            offsets: info.offsets,
            modifier,
        };

        Ok(fb)
    }
