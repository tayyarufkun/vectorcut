use image::GenericImageView;

#[derive(Clone, Debug)]
pub struct BinaryImage {
    pub width: usize,
    pub height: usize,
    /// true = siyah (foreground / kesim çizgisi), false = beyaz (arkaplan)
    pub data: Vec<bool>,
}

impl BinaryImage {
    pub fn new(width: usize, height: usize, initial: bool) -> Self {
        Self {
            width,
            height,
            data: vec![initial; width * height],
        }
    }

    #[inline(always)]
    pub fn get(&self, x: usize, y: usize) -> bool {
        if x < self.width && y < self.height {
            self.data[y * self.width + x]
        } else {
            false
        }
    }

    #[inline(always)]
    pub fn set(&mut self, x: usize, y: usize, val: bool) {
        if x < self.width && y < self.height {
            self.data[y * self.width + x] = val;
        }
    }
}

/// Verilen görsel baytlarını yükler, şeffaflığı beyaz yapar,
/// gri tonlamaya çevirir ve eşik değerine (threshold) göre saf ikili (binary) harita üretir.
pub fn process_to_binary(image_bytes: &[u8], threshold: u8) -> Result<BinaryImage, String> {
    let img = image::load_from_memory(image_bytes)
        .map_err(|e| format!("Görsel formatı çözülemedi: {}", e))?;

    let (width, height) = img.dimensions();
    let width = width as usize;
    let height = height as usize;

    if width == 0 || height == 0 {
        return Err("Görsel boyutları geçersiz (0x0)".into());
    }

    let rgba = img.to_rgba8();
    let mut binary = BinaryImage::new(width, height, false);

    for y in 0..height {
        for x in 0..width {
            let pixel = rgba.get_pixel(x as u32, y as u32);
            let r = pixel[0] as f32;
            let g = pixel[1] as f32;
            let b = pixel[2] as f32;
            let a = pixel[3] as f32 / 255.0;

            // Şeffaflığı beyaz zemin üzerine harmanla (Alpha blending over white)
            let blend_r = r * a + 255.0 * (1.0 - a);
            let blend_g = g * a + 255.0 * (1.0 - a);
            let blend_b = b * a + 255.0 * (1.0 - a);

            // Standart algısal parlaklık (Luminance)
            let gray = (0.299 * blend_r + 0.587 * blend_g + 0.114 * blend_b) as u8;

            // Çizim siyah çizgilerden oluştuğu için eşik değerinden küçük olanlar foreground (true)
            if gray <= threshold {
                binary.set(x, y, true);
            }
        }
    }

    Ok(binary)
}

/// Orijinal renkli/şeffaf görselden gerçek ön-plan (foreground) silüet maskesi çıkarır.
/// Şeffaf PNG'lerde alfa kanalını, opak görsellerde ise kenar piksellerinden tahmin edilen
/// arka plan rengine olan renk mesafesini kullanır. Böylece renkli illüstrasyonlardaki
/// açık renkli detaylar (kar, parlak alanlar vb.) dış silüeti bozmaz.
pub fn extract_foreground_mask(image_bytes: &[u8], threshold: u8) -> Result<BinaryImage, String> {
    let img = image::load_from_memory(image_bytes)
        .map_err(|e| format!("Görsel formatı çözülemedi: {}", e))?;

    let (w_u32, h_u32) = img.dimensions();
    let width = w_u32 as usize;
    let height = h_u32 as usize;

    if width == 0 || height == 0 {
        return Err("Görsel boyutları geçersiz (0x0)".into());
    }

    let rgba = img.to_rgba8();
    let mut mask = BinaryImage::new(width, height, false);

    // 1. Kenar piksellerini örnekle: şeffaflık mı var yoksa düz renkli arka plan mı?
    let mut border_rs: Vec<u8> = Vec::with_capacity((width + height) * 2);
    let mut border_gs: Vec<u8> = Vec::with_capacity((width + height) * 2);
    let mut border_bs: Vec<u8> = Vec::with_capacity((width + height) * 2);
    let mut transparent_border = 0usize;
    let mut total_border = 0usize;

    let mut sample_border = |x: usize, y: usize| {
        let p = rgba.get_pixel(x as u32, y as u32);
        total_border += 1;
        if p[3] < 200 {
            transparent_border += 1;
        } else {
            border_rs.push(p[0]);
            border_gs.push(p[1]);
            border_bs.push(p[2]);
        }
    };

    for x in 0..width {
        sample_border(x, 0);
        if height > 1 {
            sample_border(x, height - 1);
        }
    }
    for y in 1..height.saturating_sub(1) {
        sample_border(0, y);
        if width > 1 {
            sample_border(width - 1, y);
        }
    }

    // Şeffaf arka planlı PNG/WebP
    if total_border > 0 && transparent_border * 100 / total_border >= 10 {
        for y in 0..height {
            for x in 0..width {
                let p = rgba.get_pixel(x as u32, y as u32);
                if p[3] >= 32 {
                    mask.set(x, y, true);
                }
            }
        }
        return Ok(mask);
    }

    // Opak görsel: kenar piksellerinin medyan rengini arka plan olarak al
    let (bg_r, bg_g, bg_b) = if !border_rs.is_empty() {
        border_rs.sort_unstable();
        border_gs.sort_unstable();
        border_bs.sort_unstable();
        let mid = border_rs.len() / 2;
        (border_rs[mid] as f32, border_gs[mid] as f32, border_bs[mid] as f32)
    } else {
        (255.0, 255.0, 255.0)
    };

    // Eşik değerine göre arka plan renk toleransı (varsayılan threshold=210 -> ~22)
    // Yüksek threshold (250) -> daha hassas (10); düşük threshold (100) -> daha toleranslı (55)
    let color_tol = ((255.0 - threshold as f32) * 0.45).clamp(10.0, 58.0);
    let tol_sq = color_tol * color_tol;

    for y in 0..height {
        for x in 0..width {
            let p = rgba.get_pixel(x as u32, y as u32);
            let a = p[3] as f32 / 255.0;
            let r = p[0] as f32 * a + bg_r * (1.0 - a);
            let g = p[1] as f32 * a + bg_g * (1.0 - a);
            let b = p[2] as f32 * a + bg_b * (1.0 - a);

            let dr = r - bg_r;
            let dg = g - bg_g;
            let db = b - bg_b;
            let dist_sq = dr * dr + dg * dg + db * db;

            // Arka plan renginden belirgin şekilde farklıysa ön-plandır
            if dist_sq > tol_sq {
                mask.set(x, y, true);
            }
        }
    }

    Ok(mask)
}
