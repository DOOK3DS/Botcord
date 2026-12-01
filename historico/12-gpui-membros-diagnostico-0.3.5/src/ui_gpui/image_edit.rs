//! Ajuste de foto de perfil e banner antes do envio: zoom e posição dentro de uma área fixa,
//! como no editor do Discord. O recorte final é gravado como PNG temporário e enviado pelo worker.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use image::{imageops, GenericImageView, ImageFormat};

/// Área de pré-visualização da foto de perfil (quadrada, mostrada como círculo).
pub const AVATAR_FRAME: (f32, f32) = (240.0, 240.0);
/// Tamanho final da foto de perfil enviada ao Discord.
pub const AVATAR_OUTPUT: (u32, u32) = (512, 512);
/// Área de pré-visualização do banner (mesma proporção do tamanho final).
pub const BANNER_FRAME: (f32, f32) = (480.0, 170.0);
/// Tamanho final do banner enviado ao Discord.
pub const BANNER_OUTPUT: (u32, u32) = (960, 340);
/// Zoom mínimo e máximo do editor.
pub const ZOOM_RANGE: (f32, f32) = (1.0, 4.0);

/// Escala que faz a imagem cobrir a área, multiplicada pelo zoom.
pub fn display_scale(natural: (u32, u32), frame: (f32, f32), zoom: f32) -> f32 {
    let (width, height) = (natural.0 as f32, natural.1 as f32);
    (frame.0 / width).max(frame.1 / height) * zoom
}

/// Tamanho exibido da imagem dentro da área de pré-visualização.
pub fn displayed_size(natural: (u32, u32), frame: (f32, f32), zoom: f32) -> (f32, f32) {
    let scale = display_scale(natural, frame, zoom);
    (natural.0 as f32 * scale, natural.1 as f32 * scale)
}

/// Canto superior esquerdo da imagem exibida, relativo à área (com o deslocamento aplicado).
pub fn displayed_origin(natural: (u32, u32), frame: (f32, f32), zoom: f32, offset: (f32, f32)) -> (f32, f32) {
    let (width, height) = displayed_size(natural, frame, zoom);
    ((frame.0 - width) / 2.0 + offset.0, (frame.1 - height) / 2.0 + offset.1)
}

/// Maior deslocamento, em cada eixo, que mantém a área coberta pela imagem.
pub fn max_offset(natural: (u32, u32), frame: (f32, f32), zoom: f32) -> (f32, f32) {
    let (width, height) = displayed_size(natural, frame, zoom);
    ((width - frame.0).max(0.0) / 2.0, (height - frame.1).max(0.0) / 2.0)
}

/// Limita o deslocamento aos limites da imagem.
pub fn clamp_offset(natural: (u32, u32), frame: (f32, f32), zoom: f32, offset: (f32, f32)) -> (f32, f32) {
    let (limit_x, limit_y) = max_offset(natural, frame, zoom);
    (offset.0.clamp(-limit_x, limit_x), offset.1.clamp(-limit_y, limit_y))
}

/// Recorta a parte visível da imagem e grava um PNG no tamanho final.
pub fn export_crop(
    source: &Path,
    frame: (f32, f32),
    output: (u32, u32),
    zoom: f32,
    offset: (f32, f32),
    destination: &Path,
) -> Result<()> {
    let image = image::open(source).context("não foi possível abrir a imagem escolhida")?;
    let (width, height) = image.dimensions();
    let natural = (width, height);
    let scale = display_scale(natural, frame, zoom);
    let (left, top) = displayed_origin(natural, frame, zoom, offset);
    let x = (-left / scale).clamp(0.0, width as f32 - 1.0);
    let y = (-top / scale).clamp(0.0, height as f32 - 1.0);
    let crop_width = (frame.0 / scale).min(width as f32 - x).max(1.0);
    let crop_height = (frame.1 / scale).min(height as f32 - y).max(1.0);
    let cropped = imageops::crop_imm(
        &image,
        x.round() as u32,
        y.round() as u32,
        crop_width.round().max(1.0) as u32,
        crop_height.round().max(1.0) as u32,
    )
    .to_image();
    let resized = imageops::resize(&cropped, output.0, output.1, imageops::FilterType::Lanczos3);
    resized
        .save_with_format(destination, ImageFormat::Png)
        .context("não foi possível gravar a imagem recortada")?;
    Ok(())
}

/// Caminho temporário para o PNG recortado.
pub fn temp_output_path(kind: &str) -> PathBuf {
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("botcord-{kind}-{millis}.png"))
}

/// Dimensões da imagem sem decodificar tudo (para calcular a pré-visualização).
pub fn natural_size(path: &Path) -> Result<(u32, u32)> {
    image::image_dimensions(path).context("não foi possível ler o tamanho da imagem escolhida")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_png(name: &str, width: u32, height: u32) -> PathBuf {
        let path = std::env::temp_dir().join(format!("botcord-test-{name}.png"));
        let image = image::RgbaImage::from_pixel(width, height, image::Rgba([200, 30, 30, 255]));
        image.save(&path).expect("imagem de teste");
        path
    }

    #[test]
    fn offsets_stay_inside_the_image() {
        let natural = (800, 400);
        let limit = max_offset(natural, AVATAR_FRAME, 1.0);
        assert!(limit.0 > 0.0);
        let clamped = clamp_offset(natural, AVATAR_FRAME, 1.0, (9999.0, -9999.0));
        assert_eq!(clamped, (limit.0, -limit.1));
    }

    #[test]
    fn exports_avatar_and_banner_at_final_size() {
        let source = sample_png("wide", 800, 300);
        let avatar = std::env::temp_dir().join("botcord-test-avatar-out.png");
        export_crop(&source, AVATAR_FRAME, AVATAR_OUTPUT, 2.0, (0.0, 0.0), &avatar).expect("avatar");
        assert_eq!(image::image_dimensions(&avatar).unwrap(), AVATAR_OUTPUT);

        let banner = std::env::temp_dir().join("botcord-test-banner-out.png");
        export_crop(&source, BANNER_FRAME, BANNER_OUTPUT, 1.0, (0.0, 0.0), &banner).expect("banner");
        assert_eq!(image::image_dimensions(&banner).unwrap(), BANNER_OUTPUT);
    }
}
