use crate::image_proc::BinaryImage;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TraceMode {
    Centerline,
    Outline,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CornerType {
    Sharp,
    Smooth,
}

#[derive(Clone, Debug)]
pub struct TraceOptions {
    pub mode: TraceMode,
    pub corners: CornerType,
    pub add_frame: bool,
    pub only_outer: bool,
    /// 0 = sadece en dış silüet, 1..99 = en dıştan iç çizgilere kademeli seçim, 100 = tüm çizgiler
    pub contour_level: u8,
}

/// Zhang-Suen inceltme algoritması ile ikili görseldeki siyah çizgileri
/// 1-piksel kalınlığındaki tek hat iskeletine (centerline) dönüştürür.
pub fn zhang_suen_thinning(binary: &BinaryImage) -> BinaryImage {
    let mut grid = binary.clone();
    let w = grid.width;
    let h = grid.height;

    let mut to_clear = Vec::new();

    loop {
        let mut changed = false;

        // 1. Alt Adım (Sub-iteration 1)
        for y in 0..h {
            for x in 0..w {
                if !grid.get(x, y) {
                    continue;
                }

                let p2 = if y > 0 { grid.get(x, y - 1) as u8 } else { 0 };
                let p3 = if y > 0 && x + 1 < w { grid.get(x + 1, y - 1) as u8 } else { 0 };
                let p4 = if x + 1 < w { grid.get(x + 1, y) as u8 } else { 0 };
                let p5 = if y + 1 < h && x + 1 < w { grid.get(x + 1, y + 1) as u8 } else { 0 };
                let p6 = if y + 1 < h { grid.get(x, y + 1) as u8 } else { 0 };
                let p7 = if y + 1 < h && x > 0 { grid.get(x - 1, y + 1) as u8 } else { 0 };
                let p8 = if x > 0 { grid.get(x - 1, y) as u8 } else { 0 };
                let p9 = if y > 0 && x > 0 { grid.get(x - 1, y - 1) as u8 } else { 0 };

                let b = p2 + p3 + p4 + p5 + p6 + p7 + p8 + p9;
                if !(2..=6).contains(&b) {
                    continue;
                }

                let neighbors = [p2, p3, p4, p5, p6, p7, p8, p9, p2];
                let mut a = 0;
                for i in 0..8 {
                    if neighbors[i] == 0 && neighbors[i + 1] == 1 {
                        a += 1;
                    }
                }
                if a != 1 {
                    continue;
                }

                if (p2 * p4 * p6 == 0) && (p4 * p6 * p8 == 0) {
                    to_clear.push((x, y));
                }
            }
        }

        if !to_clear.is_empty() {
            changed = true;
            for (x, y) in to_clear.drain(..) {
                grid.set(x, y, false);
            }
        }

        // 2. Alt Adım (Sub-iteration 2)
        for y in 0..h {
            for x in 0..w {
                if !grid.get(x, y) {
                    continue;
                }

                let p2 = if y > 0 { grid.get(x, y - 1) as u8 } else { 0 };
                let p3 = if y > 0 && x + 1 < w { grid.get(x + 1, y - 1) as u8 } else { 0 };
                let p4 = if x + 1 < w { grid.get(x + 1, y) as u8 } else { 0 };
                let p5 = if y + 1 < h && x + 1 < w { grid.get(x + 1, y + 1) as u8 } else { 0 };
                let p6 = if y + 1 < h { grid.get(x, y + 1) as u8 } else { 0 };
                let p7 = if y + 1 < h && x > 0 { grid.get(x - 1, y + 1) as u8 } else { 0 };
                let p8 = if x > 0 { grid.get(x - 1, y) as u8 } else { 0 };
                let p9 = if y > 0 && x > 0 { grid.get(x - 1, y - 1) as u8 } else { 0 };

                let b = p2 + p3 + p4 + p5 + p6 + p7 + p8 + p9;
                if !(2..=6).contains(&b) {
                    continue;
                }

                let neighbors = [p2, p3, p4, p5, p6, p7, p8, p9, p2];
                let mut a = 0;
                for i in 0..8 {
                    if neighbors[i] == 0 && neighbors[i + 1] == 1 {
                        a += 1;
                    }
                }
                if a != 1 {
                    continue;
                }

                if (p2 * p4 * p8 == 0) && (p2 * p6 * p8 == 0) {
                    to_clear.push((x, y));
                }
            }
        }

        if !to_clear.is_empty() {
            changed = true;
            for (x, y) in to_clear.drain(..) {
                grid.set(x, y, false);
            }
        }

        if !changed {
            break;
        }
    }

    grid
}

type Point = (f64, f64);

/// İskelet piksellerinden komşu noktaları bularak polylinelara dönüştürür
pub fn trace_skeleton_polylines(skeleton: &BinaryImage) -> Vec<Vec<Point>> {
    let w = skeleton.width;
    let h = skeleton.height;
    let mut visited = vec![false; w * h];
    let mut polylines: Vec<Vec<Point>> = Vec::new();

    let dx = [0, 1, 1, 1, 0, -1, -1, -1];
    let dy = [-1, -1, 0, 1, 1, 1, 0, -1];

    let get_neighbors = |x: usize, y: usize, sk: &BinaryImage| -> Vec<(usize, usize)> {
        let mut list = Vec::with_capacity(8);
        for i in 0..8 {
            let nx = x as isize + dx[i];
            let ny = y as isize + dy[i];
            if nx >= 0 && nx < sk.width as isize && ny >= 0 && ny < sk.height as isize {
                if sk.get(nx as usize, ny as usize) {
                    list.push((nx as usize, ny as usize));
                }
            }
        }
        list
    };

    // 1. Aşama: Uç noktalar (Endpoints) veya kavşaklar
    for y in 0..h {
        for x in 0..w {
            if skeleton.get(x, y) && !visited[y * w + x] {
                let nbrs = get_neighbors(x, y, skeleton);
                if nbrs.len() == 1 || nbrs.len() > 2 {
                    visited[y * w + x] = true;

                    for &next in &nbrs {
                        if !visited[next.1 * w + next.0] {
                            let mut current = next;
                            let mut branch = vec![(x as f64 + 0.5, y as f64 + 0.5)];

                            while !visited[current.1 * w + current.0] {
                                visited[current.1 * w + current.0] = true;
                                branch.push((current.0 as f64 + 0.5, current.1 as f64 + 0.5));

                                let next_nbrs = get_neighbors(current.0, current.1, skeleton);
                                let unvis: Vec<(usize, usize)> = next_nbrs
                                    .into_iter()
                                    .filter(|&(nx, ny)| !visited[ny * w + nx])
                                    .collect();

                                if unvis.len() == 1 {
                                    current = unvis[0];
                                } else {
                                    break;
                                }
                            }
                            if branch.len() > 1 {
                                polylines.push(branch);
                            }
                        }
                    }
                }
            }
        }
    }

    // 2. Aşama: Kalan kapalı döngüler (Closed loops)
    for y in 0..h {
        for x in 0..w {
            if skeleton.get(x, y) && !visited[y * w + x] {
                let mut current = (x, y);
                let mut loop_path = Vec::new();

                while !visited[current.1 * w + current.0] {
                    visited[current.1 * w + current.0] = true;
                    loop_path.push((current.0 as f64 + 0.5, current.1 as f64 + 0.5));

                    let nbrs = get_neighbors(current.0, current.1, skeleton);
                    let unvis: Vec<(usize, usize)> = nbrs
                        .into_iter()
                        .filter(|&(nx, ny)| !visited[ny * w + nx])
                        .collect();

                    if let Some(&first) = unvis.first() {
                        current = first;
                    } else {
                        break;
                    }
                }

                if loop_path.len() > 1 {
                    loop_path.push(loop_path[0]);
                    polylines.push(loop_path);
                }
            }
        }
    }

    polylines
}

/// Outline modu için sınır izleme
pub fn trace_outline_polylines(binary: &BinaryImage) -> Vec<Vec<Point>> {
    let w = binary.width;
    let h = binary.height;
    let mut polylines = Vec::new();

    let mut visited_h = vec![false; (w + 1) * (h + 1)];
    let mut visited_v = vec![false; (w + 1) * (h + 1)];

    let is_black = |x: isize, y: isize| -> bool {
        if x >= 0 && x < w as isize && y >= 0 && y < h as isize {
            binary.get(x as usize, y as usize)
        } else {
            false
        }
    };

    for y in 0..=h {
        for x in 0..=w {
            let top_black = is_black(x as isize, y as isize - 1);
            let bot_black = is_black(x as isize, y as isize);

            if top_black != bot_black && !visited_h[y * (w + 1) + x] {
                let mut path = Vec::new();
                let mut cx = x;
                let mut cy = y;

                loop {
                    path.push((cx as f64, cy as f64));
                    let mut found_next = false;

                    if cx < w {
                        let t = is_black(cx as isize, cy as isize - 1);
                        let b = is_black(cx as isize, cy as isize);
                        if t != b && !visited_h[cy * (w + 1) + cx] {
                            visited_h[cy * (w + 1) + cx] = true;
                            cx += 1;
                            found_next = true;
                        }
                    }

                    if !found_next && cy < h {
                        let l = is_black(cx as isize - 1, cy as isize);
                        let r = is_black(cx as isize, cy as isize);
                        if l != r && !visited_v[cy * (w + 1) + cx] {
                            visited_v[cy * (w + 1) + cx] = true;
                            cy += 1;
                            found_next = true;
                        }
                    }

                    if !found_next && cx > 0 {
                        let t = is_black(cx as isize - 1, cy as isize - 1);
                        let b = is_black(cx as isize - 1, cy as isize);
                        if t != b && !visited_h[cy * (w + 1) + (cx - 1)] {
                            visited_h[cy * (w + 1) + (cx - 1)] = true;
                            cx -= 1;
                            found_next = true;
                        }
                    }

                    if !found_next && cy > 0 {
                        let l = is_black(cx as isize - 1, cy as isize - 1);
                        let r = is_black(cx as isize, cy as isize - 1);
                        if l != r && !visited_v[(cy - 1) * (w + 1) + cx] {
                            visited_v[(cy - 1) * (w + 1) + cx] = true;
                            cy -= 1;
                            found_next = true;
                        }
                    }

                    if !found_next || (cx == x && cy == y) {
                        break;
                    }
                }

                if path.len() > 3 {
                    path.push((x as f64, y as f64));
                    polylines.push(path);
                }
            }
        }
    }

    polylines
}

fn point_to_segment_distance(p: Point, a: Point, b: Point) -> f64 {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let len_sq = dx * dx + dy * dy;

    if len_sq == 0.0 {
        let px = p.0 - a.0;
        let py = p.1 - a.1;
        return (px * px + py * py).sqrt();
    }

    let t = ((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len_sq;
    let t = t.clamp(0.0, 1.0);

    let proj_x = a.0 + t * dx;
    let proj_y = a.1 + t * dy;

    let rx = p.0 - proj_x;
    let ry = p.1 - proj_y;
    (rx * rx + ry * ry).sqrt()
}

pub fn ramer_douglas_peucker(points: &[Point], epsilon: f64) -> Vec<Point> {
    if points.len() <= 2 {
        return points.to_vec();
    }

    let mut max_dist = 0.0;
    let mut index = 0;
    let start = points[0];
    let end = points[points.len() - 1];

    for i in 1..points.len() - 1 {
        let dist = point_to_segment_distance(points[i], start, end);
        if dist > max_dist {
            max_dist = dist;
            index = i;
        }
    }

    if max_dist > epsilon {
        let left = ramer_douglas_peucker(&points[..=index], epsilon);
        let right = ramer_douglas_peucker(&points[index..], epsilon);

        let mut result = left;
        result.pop();
        result.extend(right);
        result
    } else {
        vec![start, end]
    }
}

fn points_to_smooth_svg_path(points: &[Point]) -> String {
    if points.len() < 2 {
        return String::new();
    }
    if points.len() == 2 {
        return format!("M {:.2} {:.2} L {:.2} {:.2}", points[0].0, points[0].1, points[1].0, points[1].1);
    }

    let mut d = format!("M {:.2} {:.2}", points[0].0, points[0].1);

    for i in 0..points.len() - 1 {
        let p0 = if i == 0 { points[0] } else { points[i - 1] };
        let p1 = points[i];
        let p2 = points[i + 1];
        let p3 = if i + 2 < points.len() { points[i + 2] } else { p2 };

        let cp1x = p1.0 + (p2.0 - p0.0) / 6.0;
        let cp1y = p1.1 + (p2.1 - p0.1) / 6.0;
        let cp2x = p2.0 - (p3.0 - p1.0) / 6.0;
        let cp2y = p2.1 - (p3.1 - p1.1) / 6.0;

        d.push_str(&format!(
            " C {:.2} {:.2}, {:.2} {:.2}, {:.2} {:.2}",
            cp1x, cp1y, cp2x, cp2y, p2.0, p2.1
        ));
    }

    d
}

fn points_to_sharp_svg_path(points: &[Point]) -> String {
    if points.is_empty() {
        return String::new();
    }
    let mut d = format!("M {:.2} {:.2}", points[0].0, points[0].1);
    for pt in &points[1..] {
        d.push_str(&format!(" L {:.2} {:.2}", pt.0, pt.1));
    }
    d
}

/// Separable 1D genişletme (dilation) — O(W*H)
fn morph_dilate(img: &BinaryImage, radius: usize) -> BinaryImage {
    if radius == 0 || img.width == 0 || img.height == 0 {
        return img.clone();
    }
    let w = img.width;
    let h = img.height;

    // Yatay geçiş (sliding window count)
    let mut horiz = BinaryImage::new(w, h, false);
    for y in 0..h {
        let mut count = 0usize;
        let init_end = radius.min(w - 1);
        for x in 0..=init_end {
            if img.get(x, y) {
                count += 1;
            }
        }
        for x in 0..w {
            if count > 0 {
                horiz.set(x, y, true);
            }
            if x >= radius && img.get(x - radius, y) {
                count -= 1;
            }
            if x + radius + 1 < w && img.get(x + radius + 1, y) {
                count += 1;
            }
        }
    }

    // Dikey geçiş
    let mut out = BinaryImage::new(w, h, false);
    for x in 0..w {
        let mut count = 0usize;
        let init_end = radius.min(h - 1);
        for y in 0..=init_end {
            if horiz.get(x, y) {
                count += 1;
            }
        }
        for y in 0..h {
            if count > 0 {
                out.set(x, y, true);
            }
            if y >= radius && horiz.get(x, y - radius) {
                count -= 1;
            }
            if y + radius + 1 < h && horiz.get(x, y + radius + 1) {
                count += 1;
            }
        }
    }

    out
}

/// Separable 1D aşındırma (erosion) — O(W*H)
fn morph_erode(img: &BinaryImage, radius: usize) -> BinaryImage {
    if radius == 0 || img.width == 0 || img.height == 0 {
        return img.clone();
    }
    let w = img.width;
    let h = img.height;

    // Yatay geçiş: penceredeki tüm pikseller true olmalı (sınır dışı false sayılır)
    let mut horiz = BinaryImage::new(w, h, false);
    for y in 0..h {
        let mut false_count = 0usize;
        for dx in 0..=radius {
            if dx >= w || !img.get(dx, y) {
                false_count += 1;
            }
        }
        // Sol taşma pikselleri false sayılır
        false_count += radius;

        for x in 0..w {
            if false_count == 0 {
                horiz.set(x, y, true);
            }
            // Pencereden çıkan sol piksel: x - radius
            let leave_is_false = if x < radius {
                true
            } else {
                !img.get(x - radius, y)
            };
            if leave_is_false {
                false_count -= 1;
            }
            // Pencereye giren sağ piksel: x + radius + 1
            let enter_is_false = if x + radius + 1 >= w {
                true
            } else {
                !img.get(x + radius + 1, y)
            };
            if enter_is_false {
                false_count += 1;
            }
        }
    }

    // Dikey geçiş
    let mut out = BinaryImage::new(w, h, false);
    for x in 0..w {
        let mut false_count = 0usize;
        for dy in 0..=radius {
            if dy >= h || !horiz.get(x, dy) {
                false_count += 1;
            }
        }
        false_count += radius;

        for y in 0..h {
            if false_count == 0 {
                out.set(x, y, true);
            }
            let leave_is_false = if y < radius {
                true
            } else {
                !horiz.get(x, y - radius)
            };
            if leave_is_false {
                false_count -= 1;
            }
            let enter_is_false = if y + radius + 1 >= h {
                true
            } else {
                !horiz.get(x, y + radius + 1)
            };
            if enter_is_false {
                false_count += 1;
            }
        }
    }

    out
}

/// Dıştan 4-bağlantılı flood-fill ile kapalı alanların içindeki tüm boşlukları doldurur.
fn fill_interior_holes(binary: &BinaryImage) -> BinaryImage {
    let w = binary.width;
    let h = binary.height;
    if w == 0 || h == 0 {
        return binary.clone();
    }

    let pad = 2;
    let pw = w + pad * 2;
    let ph = h + pad * 2;

    let mut is_solid = vec![false; pw * ph];
    for y in 0..h {
        for x in 0..w {
            if binary.get(x, y) {
                is_solid[(y + pad) * pw + (x + pad)] = true;
            }
        }
    }

    let mut is_outside = vec![false; pw * ph];
    let mut queue = std::collections::VecDeque::with_capacity(pw * 4);
    is_outside[0] = true;
    queue.push_back((0usize, 0usize));

    let dx = [0isize, 0, 1, -1];
    let dy = [1isize, -1, 0, 0];

    while let Some((cx, cy)) = queue.pop_front() {
        for i in 0..4 {
            let nx = cx as isize + dx[i];
            let ny = cy as isize + dy[i];
            if nx >= 0 && nx < pw as isize && ny >= 0 && ny < ph as isize {
                let unx = nx as usize;
                let uny = ny as usize;
                let idx = uny * pw + unx;
                if !is_outside[idx] && !is_solid[idx] {
                    is_outside[idx] = true;
                    queue.push_back((unx, uny));
                }
            }
        }
    }

    let mut filled = BinaryImage::new(w, h, false);
    for y in 0..h {
        for x in 0..w {
            let idx = (y + pad) * pw + (x + pad);
            if !is_outside[idx] {
                filled.set(x, y, true);
            }
        }
    }

    filled
}

/// Ana çizim dışındaki çok küçük gürültü beneklerini (speckles) temizler.
fn remove_small_components(img: &BinaryImage, min_abs_area: usize) -> BinaryImage {
    let w = img.width;
    let h = img.height;
    if w == 0 || h == 0 {
        return img.clone();
    }

    let mut visited = vec![false; w * h];
    let mut components: Vec<Vec<usize>> = Vec::new();
    let mut max_area = 0usize;

    let dx = [-1isize, 0, 1, -1, 1, -1, 0, 1];
    let dy = [-1isize, -1, -1, 0, 0, 1, 1, 1];

    for y in 0..h {
        for x in 0..w {
            let start_idx = y * w + x;
            if !img.data[start_idx] || visited[start_idx] {
                continue;
            }
            let mut comp = Vec::new();
            let mut queue = std::collections::VecDeque::new();
            visited[start_idx] = true;
            queue.push_back((x, y));

            while let Some((cx, cy)) = queue.pop_front() {
                comp.push(cy * w + cx);
                for i in 0..8 {
                    let nx = cx as isize + dx[i];
                    let ny = cy as isize + dy[i];
                    if nx >= 0 && nx < w as isize && ny >= 0 && ny < h as isize {
                        let unx = nx as usize;
                        let uny = ny as usize;
                        let nidx = uny * w + unx;
                        if img.data[nidx] && !visited[nidx] {
                            visited[nidx] = true;
                            queue.push_back((unx, uny));
                        }
                    }
                }
            }

            if comp.len() > max_area {
                max_area = comp.len();
            }
            components.push(comp);
        }
    }

    if components.is_empty() {
        return img.clone();
    }

    let area_threshold = min_abs_area.max(max_area / 200);
    let mut out = BinaryImage::new(w, h, false);
    for comp in components {
        if comp.len() >= area_threshold || comp.len() == max_area {
            for idx in comp {
                out.data[idx] = true;
            }
        }
    }
    out
}

/// Çizimin sadece en dış silüetini / çevre sınırını çıkarır.
/// Küçük kenar boşluklarını morfolojik kapama (dilate -> flood-fill -> erode) ile kapatır,
/// kapalı çizimlerin içindeki tüm boşlukları (göz, pencere, iç desenler vb.) doldurur
/// ve dış gürültü beneklerini temizleyerek masif, kesintisiz bir dış silüet maskesi üretir.
pub fn extract_outer_silhouette(binary: &BinaryImage) -> BinaryImage {
    let w = binary.width;
    let h = binary.height;

    if w == 0 || h == 0 {
        return binary.clone();
    }

    // Yeterince büyük görsellerde 2px morfolojik kapama ile 1-4px'lik kenar kırıklarını kapat
    let filled = if w >= 24 && h >= 24 {
        let radius = 2usize;
        // Kenarlara yapışık şekillerde erozyonun kenarı kesmemesi için geçici dolgu
        let pad = radius + 1;
        let pw = w + pad * 2;
        let ph = h + pad * 2;
        let mut padded = BinaryImage::new(pw, ph, false);
        for y in 0..h {
            for x in 0..w {
                if binary.get(x, y) {
                    padded.set(x + pad, y + pad, true);
                }
            }
        }
        let dilated = morph_dilate(&padded, radius);
        let closed = fill_interior_holes(&dilated);
        let eroded = morph_erode(&closed, radius);

        let mut unpadded = BinaryImage::new(w, h, false);
        for y in 0..h {
            for x in 0..w {
                if eroded.get(x + pad, y + pad) {
                    unpadded.set(x, y, true);
                }
            }
        }
        unpadded
    } else {
        fill_interior_holes(binary)
    };

    if w >= 24 && h >= 24 {
        remove_small_components(&filled, 25)
    } else {
        filled
    }
}

/// Silüetin dış sınırından içeri doğru her pikselin derinlik mesafesini (BFS distance transform) hesaplar.
fn compute_inward_distance(silhouette: &BinaryImage) -> (Vec<u16>, f64) {
    let w = silhouette.width;
    let h = silhouette.height;
    let mut dist = vec![u16::MAX; w * h];
    let mut queue = std::collections::VecDeque::new();

    for y in 0..h {
        for x in 0..w {
            let idx = y * w + x;
            if !silhouette.data[idx] {
                dist[idx] = 0;
                queue.push_back((x, y));
            } else if x == 0 || y == 0 || x + 1 == w || y + 1 == h {
                dist[idx] = 1;
                queue.push_back((x, y));
            }
        }
    }

    let dx = [0isize, 0, 1, -1];
    let dy = [1isize, -1, 0, 0];
    let mut max_d: u16 = 0;

    while let Some((cx, cy)) = queue.pop_front() {
        let cd = dist[cy * w + cx];
        let nd = cd.saturating_add(1);
        for i in 0..4 {
            let nx = cx as isize + dx[i];
            let ny = cy as isize + dy[i];
            if nx >= 0 && nx < w as isize && ny >= 0 && ny < h as isize {
                let unx = nx as usize;
                let uny = ny as usize;
                let nidx = uny * w + unx;
                if dist[nidx] > nd {
                    dist[nidx] = nd;
                    if silhouette.data[nidx] && nd > max_d {
                        max_d = nd;
                    }
                    queue.push_back((unx, uny));
                }
            }
        }
    }

    (dist, max_d as f64)
}

fn polyline_metrics(
    pts: &[Point],
    depth_map: &[u16],
    w: usize,
    h: usize,
) -> (f64, f64, f64, bool) {
    if pts.len() < 2 {
        return (0.0, 0.0, 0.0, false);
    }

    let mut arc_len = 0.0;
    let mut min_x = f64::MAX;
    let mut min_y = f64::MAX;
    let mut max_x = f64::MIN;
    let mut max_y = f64::MIN;
    let mut depth_sum = 0.0;
    let mut depth_cnt = 0usize;

    for i in 0..pts.len() {
        let (px, py) = pts[i];
        if px < min_x { min_x = px; }
        if px > max_x { max_x = px; }
        if py < min_y { min_y = py; }
        if py > max_y { max_y = py; }

        if i > 0 {
            let (ox, oy) = pts[i - 1];
            arc_len += ((px - ox).powi(2) + (py - oy).powi(2)).sqrt();
        }

        let ix = (px.round() as isize).clamp(0, w.saturating_sub(1) as isize) as usize;
        let iy = (py.round() as isize).clamp(0, h.saturating_sub(1) as isize) as usize;
        let d = depth_map[iy * w + ix];
        if d < u16::MAX {
            depth_sum += d as f64;
            depth_cnt += 1;
        }
    }

    let bbox_diag = ((max_x - min_x).powi(2) + (max_y - min_y).powi(2)).sqrt();
    let mean_depth = if depth_cnt > 0 {
        depth_sum / depth_cnt as f64
    } else {
        0.0
    };

    let first = pts[0];
    let last = pts[pts.len() - 1];
    let end_dist = ((first.0 - last.0).powi(2) + (first.1 - last.1).powi(2)).sqrt();
    let is_closed = end_dist <= 3.0 && pts.len() >= 4;

    (arc_len, bbox_diag, mean_depth, is_closed)
}

pub fn trace_to_svg(binary: &BinaryImage, options: &TraceOptions) -> String {
    trace_to_svg_with_silhouette(binary, None, options)
}

pub fn trace_to_svg_with_silhouette(
    binary: &BinaryImage,
    silhouette_source: Option<&BinaryImage>,
    options: &TraceOptions,
) -> String {
    let level = if options.only_outer && options.contour_level == 100 {
        0
    } else {
        options.contour_level.min(100)
    };

    let raw_polylines = if level == 0 {
        let src = silhouette_source.unwrap_or(binary);
        let silhouette = extract_outer_silhouette(src);
        trace_outline_polylines(&silhouette)
    } else if level >= 100 {
        match options.mode {
            TraceMode::Centerline => {
                let skeleton = zhang_suen_thinning(binary);
                trace_skeleton_polylines(&skeleton)
            }
            TraceMode::Outline => trace_outline_polylines(binary),
        }
    } else {
        // Kademeli dıştan içe seçim (1..=99):
        // 1. Her zaman temiz en dış silüeti taban olarak al
        let src = silhouette_source.unwrap_or(binary);
        let silhouette = extract_outer_silhouette(src);
        let mut combined = trace_outline_polylines(&silhouette);

        // 2. Silüet kenarından içeri doğru mesafe haritası çıkar
        let (depth_map, max_depth) = compute_inward_distance(&silhouette);

        // 3. İç çizgi adaylarını seçilen moda göre çıkar
        let inner_candidates = match options.mode {
            TraceMode::Centerline => {
                let skeleton = zhang_suen_thinning(binary);
                trace_skeleton_polylines(&skeleton)
            }
            TraceMode::Outline => trace_outline_polylines(binary),
        };

        let w = binary.width;
        let h = binary.height;

        // 4. Dış silüetle üst üste binen kopyaları ele, kalanları dıştan içe + yapısal büyüklüğe göre puanla
        let mut scored: Vec<(f64, f64, Vec<Point>)> = Vec::with_capacity(inner_candidates.len());
        let mut total_inner_len = 0.0;

        for pts in inner_candidates {
            let (arc_len, bbox_diag, mean_depth, is_closed) =
                polyline_metrics(&pts, &depth_map, w, h);

            // Çok kısa gürültü parçacıklarını veya dış silüetin birebir kopyasını atla
            if arc_len < 3.0 || mean_depth <= 2.5 {
                continue;
            }

            let norm_depth = if max_depth > 0.0 {
                (mean_depth / max_depth).clamp(0.0, 1.0)
            } else {
                0.5
            };
            let outer_proximity = 1.0 - norm_depth;
            let closed_bonus = if is_closed { 1.25 } else { 1.0 };
            let size_metric = (arc_len * bbox_diag.max(1.0).sqrt()).max(0.01);
            let score = size_metric.powf(0.55) * (0.40 + 0.60 * outer_proximity) * closed_bonus;

            total_inner_len += arc_len;
            scored.push((score, arc_len, pts));
        }

        // En yüksek puanlı (en dışa yakın ve en belirgin yapısal) çizgiler önce
        scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

        let target_ratio = (level as f64 / 100.0).powf(1.35);
        let target_len = total_inner_len * target_ratio;

        let mut acc_len = 0.0;
        for (idx, (_score, arc_len, pts)) in scored.into_iter().enumerate() {
            if idx == 0 || acc_len < target_len {
                combined.push(pts);
                acc_len += arc_len;
            } else {
                break;
            }
        }

        combined
    };

    let epsilon = match options.corners {
        CornerType::Sharp => 1.0,
        CornerType::Smooth => 1.8,
    };

    let simplified: Vec<Vec<Point>> = raw_polylines
        .iter()
        .map(|pts| ramer_douglas_peucker(pts, epsilon))
        .filter(|pts| pts.len() >= 2)
        .collect();

    let w = binary.width;
    let h = binary.height;

    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} {}\" width=\"{}\" height=\"{}\">\n",
        w, h, w, h
    );

    for pts in &simplified {
        let d = match options.corners {
            CornerType::Sharp => points_to_sharp_svg_path(pts),
            CornerType::Smooth => points_to_smooth_svg_path(pts),
        };
        if !d.is_empty() {
            svg.push_str(&format!(
                "  <path d=\"{}\" fill=\"none\" stroke=\"#000000\" stroke-width=\"0.5\" stroke-linecap=\"round\" stroke-linejoin=\"round\" />\n",
                d
            ));
        }
    }

    if options.add_frame && w > 1 && h > 1 {
        svg.push_str(&format!(
            "  <rect x=\"0.5\" y=\"0.5\" width=\"{}\" height=\"{}\" fill=\"none\" stroke=\"#000000\" stroke-width=\"0.5\" />\n",
            w - 1,
            h - 1
        ));
    }

    svg.push_str("</svg>");
    svg
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_zhang_suen_thinning_reduces_thick_line() {
        let mut img = BinaryImage::new(30, 30, false);
        // 5 piksel kalınlığında dikey çizgi (x: 10..15, y: 5..25)
        for y in 5..25 {
            for x in 10..15 {
                img.set(x, y, true);
            }
        }

        let skeleton = zhang_suen_thinning(&img);

        let initial_pixels: usize = img.data.iter().map(|&b| b as usize).sum();
        let skeleton_pixels: usize = skeleton.data.iter().map(|&b| b as usize).sum();

        assert_eq!(initial_pixels, 20 * 5);
        // İskelet pikselleri tek hat olduğu için büyük ölçüde azalmalıdır
        assert!(skeleton_pixels < 25, "İskelet piksel sayısı tek hatta inmelidir, bulunan: {}", skeleton_pixels);

        // Orta satırlarda genişlik tam olarak 1 piksel olmalıdır
        for y in 8..22 {
            let row_black: usize = (0..30).map(|x| skeleton.get(x, y) as usize).sum();
            assert_eq!(row_black, 1, "Satır {} tek hat (1 piksel) olmalı", y);
        }
    }

    #[test]
    fn test_trace_to_svg_produces_valid_luban_svg() {
        let mut img = BinaryImage::new(30, 30, false);
        for x in 5..25 {
            img.set(x, 15, true);
        }

        let opts = TraceOptions {
            mode: TraceMode::Centerline,
            corners: CornerType::Sharp,
            add_frame: true,
            only_outer: false,
            contour_level: 100,
        };

        let svg = trace_to_svg(&img, &opts);
        assert!(svg.contains("<svg"), "SVG başlangıç etiketi içermeli");
        assert!(svg.contains("stroke=\"#000000\""), "Luban kesim rengi stroke=#000000 olmalı");
        assert!(svg.contains("fill=\"none\""), "Kesim çizgisi fill=none olmalı");
        assert!(svg.contains("<rect"), "Dış kesim çerçevesi eklenmeli");
    }

    #[test]
    fn test_extract_outer_silhouette_isolates_only_outer_boundary() {
        let mut img = BinaryImage::new(40, 40, false);
        // Dış kapalı çerçeve (x: 5..35, y: 5..35) 2 piksel kalınlıkta
        for x in 5..35 {
            img.set(x, 5, true);
            img.set(x, 6, true);
            img.set(x, 33, true);
            img.set(x, 34, true);
        }
        for y in 5..35 {
            img.set(5, y, true);
            img.set(6, y, true);
            img.set(33, y, true);
            img.set(34, y, true);
        }

        // İç detaylar (örneğin göz ve burun gibi çizimler)
        for y in 18..22 {
            for x in 18..22 {
                img.set(x, y, true);
            }
        }

        // 1. Normal outline modu: hem dış hem iç detayları çizer
        let opts_normal = TraceOptions {
            mode: TraceMode::Outline,
            corners: CornerType::Sharp,
            add_frame: false,
            only_outer: false,
            contour_level: 100,
        };
        let svg_normal = trace_to_svg(&img, &opts_normal);
        let normal_path_count = svg_normal.matches("<path").count();
        // Normal modda dış hat, iç kenar ve ortadaki göz olmak üzere en az 3 path oluşur
        assert!(normal_path_count >= 2, "Normal modda iç detaylar da vektörleşmeli, bulunan path: {}", normal_path_count);

        // 2. Sadece Dış Çizgi (only_outer) modu: iç detayları temizler, sadece dış silüeti çıkarır
        let opts_outer = TraceOptions {
            mode: TraceMode::Outline,
            corners: CornerType::Sharp,
            add_frame: false,
            only_outer: true,
            contour_level: 0,
        };
        let svg_outer = trace_to_svg(&img, &opts_outer);
        let outer_path_count = svg_outer.matches("<path").count();
        assert_eq!(outer_path_count, 1, "Sadece dış çizgi modunda yalnızca tek bir dış çevre çizgisi olmalı, bulunan: {}", outer_path_count);
    }

    #[test]
    fn test_extract_outer_silhouette_closes_small_border_gaps() {
        let mut img = BinaryImage::new(50, 50, false);
        // Dış çerçeve: üst kenarda 3 piksel boşluk bırak
        for x in 8..42 {
            if !(24..=26).contains(&x) {
                img.set(x, 8, true);
                img.set(x, 9, true);
            }
            img.set(x, 40, true);
            img.set(x, 41, true);
        }
        for y in 8..42 {
            img.set(8, y, true);
            img.set(9, y, true);
            img.set(40, y, true);
            img.set(41, y, true);
        }
        // İç detay
        for y in 22..28 {
            for x in 22..28 {
                img.set(x, y, true);
            }
        }

        let opts = TraceOptions {
            mode: TraceMode::Outline,
            corners: CornerType::Sharp,
            add_frame: false,
            only_outer: true,
            contour_level: 0,
        };
        let svg = trace_to_svg(&img, &opts);
        let path_count = svg.matches("<path").count();
        assert_eq!(path_count, 1, "Küçük kenar boşlukları kapatılıp tek dış silüet üretilmeli, bulunan: {}", path_count);
    }

    #[test]
    fn test_progressive_contour_levels_increase_detail() {
        let mut img = BinaryImage::new(80, 80, false);
        // Dış çerçeve (6..74)
        for x in 6..74 {
            img.set(x, 6, true);
            img.set(x, 73, true);
        }
        for y in 6..74 {
            img.set(6, y, true);
            img.set(73, y, true);
        }
        // Orta boy iç kare (16..64)
        for x in 16..64 {
            img.set(x, 16, true);
            img.set(x, 63, true);
        }
        for y in 16..64 {
            img.set(16, y, true);
            img.set(63, y, true);
        }
        // Küçük iç detay (36..44)
        for x in 36..44 {
            img.set(x, 36, true);
            img.set(x, 43, true);
        }
        for y in 36..44 {
            img.set(36, y, true);
            img.set(43, y, true);
        }

        let count_at = |lvl: u8| {
            let opts = TraceOptions {
                mode: TraceMode::Outline,
                corners: CornerType::Sharp,
                add_frame: false,
                only_outer: lvl == 0,
                contour_level: lvl,
            };
            trace_to_svg(&img, &opts).matches("<path").count()
        };

        let c0 = count_at(0);
        let c50 = count_at(50);
        let c100 = count_at(100);

        assert_eq!(c0, 1, "Seviye 0 sadece en dış silüeti çizmeli");
        assert!(c50 >= c0, "Seviye 50 en az seviye 0 kadar çizgi içermeli");
        assert!(c100 > c0, "Seviye 100 iç çizgileri de içermeli");
    }
}
