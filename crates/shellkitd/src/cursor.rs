//! Cursor XCursor do sistema para a sessão DRM.
//!
//! Segue o mesmo modelo do Domicile e do Anvil: o tema e suas heranças vêm do
//! disco, o tamanho nominal mais próximo é escolhido e os delays animam os
//! frames. O hotspot acompanha o frame; a textura é importada pelo Smithay sem
//! readback. A seta mínima só existe quando nem o cursor `default` pode ser lido.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::rc::Rc;
use std::time::Instant;

use cursor_icon::CursorIcon;
use servo::Cursor;
use smithay::utils::{Buffer, Physical, Point, Rectangle, Size, Transform};
use xcursor::parser::{parse_xcursor, Image};
use xcursor::CursorTheme;

pub struct XCursor {
    theme: CursorTheme,
    size: u32,
    started: Instant,
    icons: HashMap<CursorIcon, Rc<Vec<Image>>>,
}

pub type CursorCacheKey = (CursorIcon, u32, usize);

pub struct CursorImage {
    pub image: Image,
    pub cache_key: CursorCacheKey,
    requested_size: u32,
}

pub struct CursorGeometry {
    pub bitmap_size: Size<i32, Buffer>,
    pub rendered_size: Size<i32, Physical>,
    pub hotspot: Point<i32, Physical>,
}

impl CursorImage {
    /// Escala do bitmap escolhido para o tamanho lógico pedido, como o
    /// `image_scale` do Domicile. O hotspot usa esta mesma razão.
    pub fn render_scale(&self) -> f64 {
        f64::from(self.requested_size) / f64::from(self.image.size.max(1))
    }

    /// Aplica a rotação inversa da saída à geometria. A projeção do frame
    /// volta a girar o conjunto, deixando o cursor upright como no Domicile.
    pub fn geometry(&self, transform: Transform) -> CursorGeometry {
        let scale = self.render_scale();
        let bitmap_size =
            Size::<i32, Buffer>::from((self.image.width as i32, self.image.height as i32));
        let upright_size = Size::<i32, Physical>::from((
            (f64::from(self.image.width) * scale).ceil() as i32,
            (f64::from(self.image.height) * scale).ceil() as i32,
        ));
        let upright_hotspot = Point::<i32, Physical>::from((
            (f64::from(self.image.xhot) * scale).round() as i32,
            (f64::from(self.image.yhot) * scale).round() as i32,
        ));
        CursorGeometry {
            bitmap_size: transform.transform_size(bitmap_size),
            rendered_size: transform.transform_size(upright_size),
            hotspot: transform.transform_point_in(upright_hotspot, &upright_size),
        }
    }

    /// Gira os pixels já carregados do arquivo; não lê framebuffer nem textura.
    /// Só é chamado quando o frame/transform ainda não tem textura no cache.
    pub fn turned_pixels(&self, transform: Transform) -> Vec<u8> {
        if transform == Transform::Normal {
            return self.image.pixels_rgba.clone();
        }
        let source_size =
            Size::<i32, Buffer>::from((self.image.width as i32, self.image.height as i32));
        let target_size = transform.transform_size(source_size);
        let mut pixels = vec![0_u8; self.image.pixels_rgba.len()];
        for y in 0..source_size.h {
            for x in 0..source_size.w {
                let source = Rectangle::<i32, Buffer>::new((x, y).into(), (1, 1).into());
                let target = transform.transform_rect_in(source, &source_size);
                let source_offset = ((y * source_size.w + x) * 4) as usize;
                let target_offset = ((target.loc.y * target_size.w + target.loc.x) * 4) as usize;
                pixels[target_offset..target_offset + 4]
                    .copy_from_slice(&self.image.pixels_rgba[source_offset..source_offset + 4]);
            }
        }
        pixels
    }
}

impl XCursor {
    pub fn load() -> Self {
        let theme_name = std::env::var("XCURSOR_THEME").unwrap_or_else(|_| "default".to_string());
        let size = std::env::var("XCURSOR_SIZE")
            .ok()
            .and_then(|value| value.parse::<u32>().ok())
            .filter(|size| *size > 0)
            .unwrap_or(24);
        let theme = CursorTheme::load(&theme_name);
        let default = match load_icon(&theme, CursorIcon::Default) {
            Some(images) => {
                crate::log!(
                    "[m4] cursor XCursor theme={theme_name} size={size} default_frames={}",
                    images.len()
                );
                images
            }
            None => {
                crate::log!(
                    "[m4] cursor XCursor theme={theme_name} sem default; usando seta fallback"
                );
                fallback_images()
            }
        };
        let mut icons = HashMap::new();
        icons.insert(CursorIcon::Default, Rc::new(default));
        Self {
            theme,
            size,
            started: Instant::now(),
            icons,
        }
    }

    pub fn get_image(&mut self, icon: CursorIcon, scale: u32) -> CursorImage {
        let requested_size = self.size.saturating_mul(scale.max(1));
        let default = Rc::clone(&self.icons[&CursorIcon::Default]);
        let images = self
            .icons
            .entry(icon)
            .or_insert_with(|| load_icon(&self.theme, icon).map(Rc::new).unwrap_or(default));
        let (frame_index, image) =
            select_frame_entry(self.started.elapsed().as_millis(), requested_size, images)
                .unwrap_or_else(|| (0, fallback_images().remove(0)));
        CursorImage {
            cache_key: (icon, image.size, frame_index),
            image,
            requested_size,
        }
    }
}

fn load_icon(theme: &CursorTheme, icon: CursorIcon) -> Option<Vec<Image>> {
    for name in std::iter::once(icon.name()).chain(icon.alt_names().iter().copied()) {
        let Some(path) = theme.load_icon(name) else {
            continue;
        };
        let Ok(mut file) = File::open(path) else {
            continue;
        };
        let mut bytes = Vec::new();
        if file.read_to_end(&mut bytes).is_err() {
            continue;
        }
        if let Some(images) = parse_xcursor(&bytes).filter(|images| !images.is_empty()) {
            return Some(images);
        }
    }
    None
}

fn nearest_images(size: u32, images: &[Image]) -> impl Iterator<Item = (usize, &Image)> {
    let nearest = images
        .iter()
        .min_by_key(|image| {
            (
                (i64::from(image.size) - i64::from(size)).abs(),
                Reverse(image.size),
            )
        })
        .expect("nearest_images exige ao menos um frame");
    images
        .iter()
        .enumerate()
        .filter(move |(_, image)| image.size == nearest.size)
}

fn select_frame_entry(mut millis: u128, size: u32, images: &[Image]) -> Option<(usize, Image)> {
    let (first_index, first) = nearest_images(size, images).next()?;
    let first = (first_index, first.clone());
    let total = nearest_images(size, images)
        .fold(0_u128, |total, (_, image)| total + u128::from(image.delay));
    if total == 0 {
        return Some(first);
    }
    millis %= total;
    for (index, image) in nearest_images(size, images) {
        if millis < u128::from(image.delay) {
            return Some((index, image.clone()));
        }
        millis -= u128::from(image.delay);
    }
    Some(first)
}

#[cfg(test)]
fn select_frame(millis: u128, size: u32, images: &[Image]) -> Option<Image> {
    select_frame_entry(millis, size, images).map(|(_, image)| image)
}

fn fallback_images() -> Vec<Image> {
    let width = 24_u32;
    let height = 24_u32;
    let mut pixels_rgba = vec![0_u8; (width * height * 4) as usize];
    let shape = [
        (0_u32, 0_u32, 4_u32, 4_u32),
        (2, 4, 8, 4),
        (4, 8, 12, 4),
        (6, 12, 16, 4),
        (8, 16, 4, 8),
    ];
    for (dx, dy, w, h) in shape {
        for y in dy..dy + h {
            for x in dx..dx + w {
                let offset = ((y * width + x) * 4) as usize;
                pixels_rgba[offset..offset + 4].copy_from_slice(&[255, 255, 255, 255]);
            }
        }
    }
    vec![Image {
        size: 24,
        width,
        height,
        xhot: 0,
        yhot: 0,
        delay: 0,
        pixels_rgba,
        pixels_argb: Vec::new(),
    }]
}

pub fn icon_for_servo(cursor: Cursor) -> Option<CursorIcon> {
    let icon = match cursor {
        Cursor::None => return None,
        Cursor::Pointer => CursorIcon::Pointer,
        Cursor::ContextMenu => CursorIcon::ContextMenu,
        Cursor::Help => CursorIcon::Help,
        Cursor::Progress => CursorIcon::Progress,
        Cursor::Wait => CursorIcon::Wait,
        Cursor::Cell => CursorIcon::Cell,
        Cursor::Crosshair => CursorIcon::Crosshair,
        Cursor::Text => CursorIcon::Text,
        Cursor::VerticalText => CursorIcon::VerticalText,
        Cursor::Alias => CursorIcon::Alias,
        Cursor::Copy => CursorIcon::Copy,
        Cursor::Move => CursorIcon::Move,
        Cursor::NoDrop => CursorIcon::NoDrop,
        Cursor::NotAllowed => CursorIcon::NotAllowed,
        Cursor::Grab => CursorIcon::Grab,
        Cursor::Grabbing => CursorIcon::Grabbing,
        Cursor::EResize => CursorIcon::EResize,
        Cursor::NResize => CursorIcon::NResize,
        Cursor::NeResize => CursorIcon::NeResize,
        Cursor::NwResize => CursorIcon::NwResize,
        Cursor::SResize => CursorIcon::SResize,
        Cursor::SeResize => CursorIcon::SeResize,
        Cursor::SwResize => CursorIcon::SwResize,
        Cursor::WResize => CursorIcon::WResize,
        Cursor::EwResize => CursorIcon::EwResize,
        Cursor::NsResize => CursorIcon::NsResize,
        Cursor::NeswResize => CursorIcon::NeswResize,
        Cursor::NwseResize => CursorIcon::NwseResize,
        Cursor::ColResize => CursorIcon::ColResize,
        Cursor::RowResize => CursorIcon::RowResize,
        Cursor::AllScroll => CursorIcon::AllScroll,
        Cursor::ZoomIn => CursorIcon::ZoomIn,
        Cursor::ZoomOut => CursorIcon::ZoomOut,
        _ => CursorIcon::Default,
    };
    Some(icon)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(size: u32, delay: u32) -> Image {
        Image {
            size,
            width: size,
            height: size,
            xhot: 3,
            yhot: 4,
            delay,
            pixels_rgba: vec![255; (size * size * 4) as usize],
            pixels_argb: Vec::new(),
        }
    }

    #[test]
    fn seleciona_o_tamanho_nominal_mais_proximo_e_o_maior_no_empate() {
        let images = vec![image(24, 0), image(48, 0), image(96, 0)];
        assert_eq!(select_frame(0, 40, &images).unwrap().size, 48);
        assert_eq!(select_frame(0, 36, &images).unwrap().size, 48);
        assert_eq!(select_frame(0, 80, &images).unwrap().size, 96);
    }

    #[test]
    fn anima_somente_os_frames_do_tamanho_escolhido() {
        let images = vec![image(24, 50), image(24, 100), image(48, 25)];
        assert_eq!(select_frame(0, 24, &images).unwrap().delay, 50);
        assert_eq!(select_frame(49, 24, &images).unwrap().delay, 50);
        assert_eq!(select_frame(50, 24, &images).unwrap().delay, 100);
        assert_eq!(select_frame(149, 24, &images).unwrap().delay, 100);
        assert_eq!(select_frame(150, 24, &images).unwrap().delay, 50);
    }

    #[test]
    fn escala_bitmap_e_hotspot_pelo_tamanho_pedido() {
        let cursor = CursorImage {
            image: image(24, 0),
            cache_key: (CursorIcon::Default, 24, 0),
            requested_size: 48,
        };
        assert_eq!(cursor.render_scale(), 2.0);
        let geometry = cursor.geometry(Transform::Normal);
        assert_eq!(geometry.bitmap_size, Size::from((24, 24)));
        assert_eq!(geometry.rendered_size, Size::from((48, 48)));
        assert_eq!(geometry.hotspot, Point::from((6, 8)));
    }

    #[test]
    fn rotaciona_pixels_e_hotspot_sem_readback() {
        let cursor = CursorImage {
            image: Image {
                size: 2,
                width: 2,
                height: 3,
                xhot: 0,
                yhot: 1,
                delay: 0,
                pixels_rgba: (0..24).collect(),
                pixels_argb: Vec::new(),
            },
            cache_key: (CursorIcon::Default, 2, 0),
            requested_size: 2,
        };
        let geometry = cursor.geometry(Transform::_90);
        assert_eq!(geometry.bitmap_size, Size::from((3, 2)));
        assert_eq!(geometry.rendered_size, Size::from((3, 2)));
        assert_eq!(geometry.hotspot, Point::from((2, 0)));
        let pixels = cursor.turned_pixels(Transform::_90);
        assert_eq!(&pixels[8..12], &[0, 1, 2, 3]);
        assert_eq!(&pixels[12..16], &[20, 21, 22, 23]);
        assert_eq!(
            cursor.turned_pixels(Transform::Normal),
            (0..24).collect::<Vec<u8>>()
        );
    }

    #[test]
    fn fallback_e_valido_e_o_cursor_none_fica_oculto() {
        let fallback = fallback_images().remove(0);
        assert_eq!(
            fallback.pixels_rgba.len(),
            (fallback.width * fallback.height * 4) as usize
        );
        assert!(fallback
            .pixels_rgba
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[3] != 0));
        assert_eq!(icon_for_servo(Cursor::None), None);
        assert_eq!(icon_for_servo(Cursor::Text), Some(CursorIcon::Text));
        assert_eq!(
            icon_for_servo(Cursor::VerticalText),
            Some(CursorIcon::VerticalText)
        );
    }
}
