//! A tiny vector drawing (mm, y down) with SVG, PDF and DXF writers.
//! Text is converted to strokes so that EDA importers keep it.

use std::fmt::Write;
use std::io::Write as _;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    Cut,
    Guide,
    Text,
}

#[derive(Clone, Debug)]
pub enum Prim {
    Line((f64, f64), (f64, f64), Ink),
    Circle((f64, f64), f64, Ink),
}

/// A picture under the lines, placed by its top-left corner (mm). Only the
/// PDF writer and the on-screen preview use it.
#[derive(Clone, Debug)]
pub struct Image {
    pub at: (f64, f64),
    pub size: (f64, f64),
    pub pixels: (u32, u32),
    pub rgb: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct Drawing {
    /// Top-left corner and size of the page, in drawing coordinates.
    pub origin: (f64, f64),
    pub size: (f64, f64),
    pub prims: Vec<Prim>,
    pub image: Option<Image>,
}

impl Drawing {
    pub fn new(origin: (f64, f64), size: (f64, f64)) -> Self {
        Drawing { origin, size, prims: vec![], image: None }
    }
    pub fn line(&mut self, a: (f64, f64), b: (f64, f64), ink: Ink) {
        self.prims.push(Prim::Line(a, b, ink));
    }
    pub fn dashed(&mut self, a: (f64, f64), b: (f64, f64), ink: Ink) {
        let len = (b.0 - a.0).hypot(b.1 - a.1);
        if len <= 0.0 {
            return;
        }
        let at = |t: f64| (a.0 + (b.0 - a.0) * t / len, a.1 + (b.1 - a.1) * t / len);
        let mut t = 0.0;
        while t < len {
            self.line(at(t), at((t + 1.5).min(len)), ink);
            t += 2.5;
        }
    }
    pub fn circle(&mut self, c: (f64, f64), d: f64, ink: Ink) {
        self.prims.push(Prim::Circle(c, d / 2.0, ink));
    }
    pub fn rect(&mut self, c: (f64, f64), w: f64, h: f64, ink: Ink, dashed: bool) {
        let (x0, y0, x1, y1) = (c.0 - w / 2.0, c.1 - h / 2.0, c.0 + w / 2.0, c.1 + h / 2.0);
        let p = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
        for i in 0..4 {
            if dashed {
                self.dashed(p[i], p[(i + 1) % 4], ink);
            } else {
                self.line(p[i], p[(i + 1) % 4], ink);
            }
        }
    }
    /// Four arms meeting at the centre, so CAD tools can snap to it.
    pub fn cross(&mut self, c: (f64, f64), arm: f64, ink: Ink) {
        for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            self.line(c, (c.0 + dx * arm, c.1 + dy * arm), ink);
        }
    }
    /// Text starting at x.
    pub fn text_left(&mut self, at: (f64, f64), h: f64, s: &str) {
        let n = s.chars().count() as f64;
        self.text((at.0 + (n * 5.5 - 1.5) * h / 12.0, at.1), h, s);
    }
    /// Text of cap height `h`, horizontally centred on x, top at y.
    pub fn text(&mut self, at: (f64, f64), h: f64, s: &str) {
        let unit = h / 6.0;
        let n = s.chars().count() as f64;
        let mut x = at.0 - (n * 5.5 - 1.5) * unit / 2.0;
        for c in s.chars() {
            for stroke in glyph(c.to_ascii_uppercase()).split_whitespace() {
                let pts: Vec<(f64, f64)> = stroke
                    .as_bytes()
                    .chunks(2)
                    .map(|p| (x + (p[0] - b'0') as f64 * unit, at.1 + (p[1] - b'0') as f64 * unit))
                    .collect();
                for w in pts.windows(2) {
                    self.line(w[0], w[1], Ink::Text);
                }
            }
            x += 5.5 * unit;
        }
    }

    /// A label: its strokes turned `turn` degrees clockwise about `c`.
    pub fn label(&mut self, c: (f64, f64), turn: f64, h: f64, s: &str, bold: bool, italic: bool) {
        for (a, b) in text_strokes(s, h, bold, italic) {
            let (sin, cos) = turn.to_radians().sin_cos();
            let at = |p: (f64, f64)| (c.0 + p.0 * cos - p.1 * sin, c.1 + p.0 * sin + p.1 * cos);
            self.line(at(a), at(b), Ink::Text);
        }
    }

    pub fn to_svg(&self) -> String {
        let ((ox, oy), (w, h)) = (self.origin, self.size);
        let mut s = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w:.3}mm\" height=\"{h:.3}mm\" viewBox=\"0 0 {w:.3} {h:.3}\">\n"
        );
        let style = |i: Ink| match i {
            Ink::Cut => "stroke=\"#000000\" stroke-width=\"0.2\"",
            Ink::Guide => "stroke=\"#3070c0\" stroke-width=\"0.12\"",
            Ink::Text => "stroke=\"#000000\" stroke-width=\"0.15\"",
        };
        for p in &self.prims {
            match *p {
                Prim::Line(a, b, i) => writeln!(
                    s,
                    "<line x1=\"{:.3}\" y1=\"{:.3}\" x2=\"{:.3}\" y2=\"{:.3}\" fill=\"none\" {}/>",
                    a.0 - ox, a.1 - oy, b.0 - ox, b.1 - oy, style(i)
                ),
                Prim::Circle(c, r, i) => writeln!(
                    s,
                    "<circle cx=\"{:.3}\" cy=\"{:.3}\" r=\"{r:.3}\" fill=\"none\" {}/>",
                    c.0 - ox, c.1 - oy, style(i)
                ),
            }
            .unwrap();
        }
        s + "</svg>\n"
    }

    /// DXF (R12 entities). y is flipped because DXF is y-up.
    pub fn to_dxf(&self) -> String {
        let ((ox, oy), (_, h)) = (self.origin, self.size);
        let fx = |x: f64| x - ox;
        let fy = |y: f64| h - (y - oy);
        let layer = |i: Ink| match i {
            Ink::Cut => "OUTLINE",
            Ink::Guide => "GUIDE",
            Ink::Text => "TEXT",
        };
        let mut s = String::from("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
        for p in &self.prims {
            match *p {
                Prim::Line(a, b, i) => write!(
                    s,
                    "0\nLINE\n8\n{}\n10\n{:.4}\n20\n{:.4}\n11\n{:.4}\n21\n{:.4}\n",
                    layer(i), fx(a.0), fy(a.1), fx(b.0), fy(b.1)
                ),
                Prim::Circle(c, r, i) => write!(
                    s,
                    "0\nCIRCLE\n8\n{}\n10\n{:.4}\n20\n{:.4}\n40\n{r:.4}\n",
                    layer(i), fx(c.0), fy(c.1)
                ),
            }
            .unwrap();
        }
        s + "0\nENDSEC\n0\nEOF\n"
    }

    /// One-page PDF at true size, centred on A4 or A3 (or a custom page).
    pub fn to_pdf(&self) -> Vec<u8> {
        let (w, h) = self.size;
        let pages = [(210.0, 297.0), (297.0, 210.0), (297.0, 420.0), (420.0, 297.0)];
        let paper = pages
            .into_iter()
            .find(|&(pw, ph)| w <= pw && h <= ph)
            .unwrap_or((w + 20.0, h + 20.0));
        pdf(&[(self, paper)])
    }

    /// PDF drawing commands for this drawing centred on a page.
    fn pdf_content(&self, (pw, ph): (f64, f64)) -> String {
        let (w, h) = self.size;
        let k = 72.0 / 25.4;
        let x = |v: f64| (v - self.origin.0 + (pw - w) / 2.0) * k;
        let y = |v: f64| (ph - (v - self.origin.1 + (ph - h) / 2.0)) * k;
        let mut c = String::from("1 J 1 j\n");
        if let Some(i) = &self.image {
            let (iw, ih) = i.size;
            writeln!(c, "q {:.3} 0 0 {:.3} {:.3} {:.3} cm /Im Do Q", iw * k, ih * k, x(i.at.0), y(i.at.1 + ih)).unwrap();
        }
        for p in &self.prims {
            let ink = match *p {
                Prim::Line(_, _, i) | Prim::Circle(_, _, i) => i,
            };
            c += match ink {
                Ink::Cut => "0 0 0 RG 0.57 w\n",
                Ink::Guide => "0.19 0.44 0.75 RG 0.34 w\n",
                Ink::Text => "0 0 0 RG 0.43 w\n",
            };
            match *p {
                Prim::Line(a, b, _) => {
                    writeln!(c, "{:.3} {:.3} m {:.3} {:.3} l S", x(a.0), y(a.1), x(b.0), y(b.1)).unwrap()
                }
                Prim::Circle((cx, cy), r, _) => {
                    let (cx, cy, r) = (x(cx), y(cy), r * k);
                    let t = r * 0.5522847498;
                    writeln!(c, "{:.3} {cy:.3} m", cx + r).unwrap();
                    for q in [
                        [cx + r, cy + t, cx + t, cy + r, cx, cy + r],
                        [cx - t, cy + r, cx - r, cy + t, cx - r, cy],
                        [cx - r, cy - t, cx - t, cy - r, cx, cy - r],
                        [cx + t, cy - r, cx + r, cy - t, cx + r, cy],
                    ] {
                        writeln!(c, "{:.3} {:.3} {:.3} {:.3} {:.3} {:.3} c", q[0], q[1], q[2], q[3], q[4], q[5]).unwrap();
                    }
                    c += "S\n";
                }
            }
        }
        c
    }
}

fn stream(dict: &str, data: &[u8]) -> Vec<u8> {
    let mut o = format!("<< {dict}/Length {} >>\nstream\n", data.len()).into_bytes();
    o.extend_from_slice(data);
    o.extend_from_slice(b"\nendstream");
    o
}

fn deflate(data: &[u8]) -> Vec<u8> {
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    // Writing to memory cannot fail.
    z.write_all(data).and_then(|_| z.finish()).expect("in-memory compression")
}

/// A PDF with one drawing per page, each centred at true size on its own
/// paper size (mm).
pub fn pdf(pages: &[(&Drawing, (f64, f64))]) -> Vec<u8> {
    let k = 72.0 / 25.4;
    // Objects 1 and 2 are the catalogue and page list, filled in at the end.
    let mut objs: Vec<Vec<u8>> = vec![vec![], vec![]];
    let mut kids = String::new();
    for &(d, paper) in pages {
        let mut resources = String::new();
        if let Some(i) = &d.image {
            let dict = format!(
                "/Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode ",
                i.pixels.0, i.pixels.1
            );
            objs.push(stream(&dict, &deflate(&i.rgb)));
            resources = format!("/XObject << /Im {} 0 R >>", objs.len());
        }
        objs.push(stream("", d.pdf_content(paper).as_bytes()));
        let content = objs.len();
        let page = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.3} {:.3}] /Contents {content} 0 R /Resources << {resources} >> >>",
            paper.0 * k,
            paper.1 * k
        );
        objs.push(page.into_bytes());
        write!(kids, "{} 0 R ", objs.len()).unwrap();
    }
    objs[0] = b"<< /Type /Catalog /Pages 2 0 R /ViewerPreferences << /PrintScaling /None >> >>".to_vec();
    objs[1] = format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.trim(), pages.len()).into_bytes();

    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = vec![];
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(o);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    let mut tail = format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1);
    for o in offsets {
        writeln!(tail, "{o:010} 00000 n ").unwrap();
    }
    write!(tail, "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).unwrap();
    out.extend_from_slice(tail.as_bytes());
    out
}

/// Strokes on a 4 (wide) by 6 (tall) grid: each word is a polyline of x,y digits.
/// Width and height of a line of text with capitals `h` high.
pub fn text_size(s: &str, h: f64) -> (f64, f64) {
    let n = s.chars().count().max(1) as f64;
    ((n * 5.5 - 1.5) * h / 6.0, h)
}

/// The strokes of a line of text centred on the origin, x right and y down.
/// Italic leans the letters; bold draws each stroke twice, a little apart.
pub fn text_strokes(s: &str, h: f64, bold: bool, italic: bool) -> Vec<((f64, f64), (f64, f64))> {
    let unit = h / 6.0;
    let (w, _) = text_size(s, h);
    let mut out = vec![];
    let mut x = -w / 2.0;
    for c in s.chars() {
        for stroke in glyph(c.to_ascii_uppercase()).split_whitespace() {
            let pts: Vec<(f64, f64)> = stroke
                .as_bytes()
                .chunks(2)
                .map(|p| {
                    let (gx, gy) = ((p[0] - b'0') as f64, (p[1] - b'0') as f64);
                    let lean = if italic { (6.0 - gy) * 0.22 } else { 0.0 };
                    (x + (gx + lean) * unit, (gy - 3.0) * unit)
                })
                .collect();
            for p in pts.windows(2) {
                out.push((p[0], p[1]));
                if bold {
                    let k = h * 0.07;
                    out.push(((p[0].0 + k, p[0].1), (p[1].0 + k, p[1].1)));
                }
            }
        }
        x += 5.5 * unit;
    }
    out
}

fn glyph(c: char) -> &'static str {
    match c {
        'A' => "0602204246 0444",
        'B' => "06003041423303 3344453606",
        'C' => "4130100105163645",
        'D' => "06002042442606",
        'E' => "40000646 0333",
        'F' => "400006 0333",
        'G' => "41301001051636454323",
        'H' => "0006 4046 0343",
        'I' => "1030 2026 1636",
        'J' => "4045361605",
        'K' => "0006 4004 1346",
        'L' => "000646",
        'M' => "0600234046",
        'N' => "06004640",
        'O' => "103041453616050110",
        'P' => "06003041423303",
        'Q' => "103041453616050110 2446",
        'R' => "06003041423303 2346",
        'S' => "413010010213334445361605",
        'T' => "0040 2026",
        'U' => "000516364540",
        'V' => "002640",
        'W' => "0016233640",
        'X' => "0046 4006",
        'Y' => "002340 2326",
        'Z' => "00400646",
        '0' => "103041453616050110 1540",
        '1' => "112026 1636",
        '2' => "01103041420646",
        '3' => "01103041423313 334445361605",
        '4' => "36300444",
        '5' => "400002324345361605",
        '6' => "30100105163645443303",
        '7' => "004016",
        '8' => "103041423313020110 133344453616050413",
        '9' => "43130201103041453616",
        '.' => "2526",
        ',' => "2516",
        '-' => "1333",
        '+' => "1333 2224",
        '/' => "0640",
        ':' => "2122 2425",
        '(' => "30111536",
        ')' => "10313516",
        '%' => "0640 0011 3546",
        '_' => "0646",
        '=' => "1232 1434",
        '\'' => "2021",
        '#' => "1016 3036 0242 0444",
        'Ø' => "103041453616050110 0640",
        ' ' => "",
        _ => "0040460600",
    }
}
