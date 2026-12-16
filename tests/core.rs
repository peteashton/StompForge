use stompforge::arrange::*;
use stompforge::check::{check, overlap, Severity};
use stompforge::export::*;
use stompforge::library::Library;
use stompforge::model::*;
use stompforge::project_file;

fn errors(p: &Project) -> Vec<String> {
    check(p).into_iter().filter(|i| i.severity == Severity::Error).map(|i| i.message).collect()
}
fn part(n: &str) -> Part {
    parts().into_iter().find(|p| p.name == n).unwrap()
}

#[test]
fn example_has_no_errors() {
    assert_eq!(errors(&Project::example()), Vec::<String>::new());
}

#[test]
fn shape_overlap() {
    let c = Shape::Circle { d: 10.0 };
    let r = Shape::Rect { w: 10.0, h: 10.0 };
    assert!(overlap(c, (0.0, 0.0), c, (9.0, 0.0)) > 0.0);
    assert!(overlap(c, (0.0, 0.0), c, (11.0, 0.0)) < 0.0);
    // Diagonal corner of a square is clear of a circle that a box test would hit.
    assert!(overlap(c, (0.0, 0.0), r, (9.0, 9.0)) < 0.0);
}

#[test]
fn detects_overlaps_walls_and_cross_face_collisions() {
    let mut p = Project::default(); // 1590B
    p.add(part("Pot 16mm"), Face::Front, 0.0, 0.0);
    p.add(part("Pot 16mm"), Face::Front, 10.0, 0.0);
    assert!(errors(&p).iter().any(|m| m.contains("overlap")));
    let mut p = Project::default();
    p.add(part("Pot 24mm"), Face::Front, 25.0, 0.0);
    assert!(errors(&p).iter().any(|m| m.contains("walls")));
    let mut p = Project::default();
    p.add(part("Pot 16mm"), Face::Front, -18.0, 0.0);
    p.add(part("Jack 1/4in compact"), Face::Left, 0.0, 13.0);
    assert!(errors(&p).iter().any(|m| m.contains("collide")), "{:?}", errors(&p));
}

#[test]
fn hole_positions_on_the_template() {
    let p = Project::example();
    let e = &p.enclosure;
    let d = drill_template(&p);
    let svg = d.to_svg();
    for it in &p.items {
        let (x, y) = to_sheet(e, it.face, it.u, it.v);
        let needle = format!("cx=\"{:.3}\" cy=\"{:.3}\"", x - d.origin.0, y - d.origin.1);
        assert!(svg.contains(&needle), "{} missing", it.label);
    }
    // A left-side jack 17 mm down sits 17 mm outside the left face edge.
    assert_eq!(to_sheet(e, Face::Left, -20.0, 17.0), (-e.width / 2.0 - 17.0, -20.0));
}

#[test]
fn pcb_guide_mirrors_and_rotation_moves_offset() {
    let mut p = Project::default();
    let mut off = part("Pot 16mm");
    off.offset = (0.0, 5.0);
    p.add(off, Face::Front, 10.0, 0.0);
    p.items[0].turns = 1;
    assert_eq!(p.items[0].body_centre(), (5.0, 0.0));
    assert!(positions_csv(&p).contains(",10.000,0.000,90,"));
    p.mirror_pcb = true;
    assert!(positions_csv(&p).contains(",-10.000,0.000,90,"));
}

#[test]
fn project_round_trips_and_files_are_written() {
    let p = Project::example();
    let back: Project = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
    assert_eq!(p, back);
    let dir = std::env::temp_dir().join(format!("stompforge-test-{}", std::process::id()));
    export(&p, &dir, &ExportFile::ALL).unwrap();
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 7);
    let pdf = std::fs::read(dir.join("drill-template.pdf")).unwrap();
    assert!(pdf.starts_with(b"%PDF") && pdf.ends_with(b"%%EOF\n"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn only_chosen_files_are_exported() {
    let dir = std::env::temp_dir().join(format!("stompforge-one-{}", std::process::id()));
    export(&Project::example(), &dir, &[ExportFile::DrillPdf]).unwrap();
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn old_projects_without_artwork_still_open() {
    let p: Project = serde_json::from_str(include_str!("old-project.json")).unwrap();
    assert!(p.artwork.is_none());
}

#[test]
fn sheet_coordinates_round_trip() {
    let e = Project::example().enclosure;
    for f in Face::ALL {
        let s = to_sheet(&e, f, 7.0, 11.0);
        assert_eq!(from_sheet(&e, f, s.0, s.1), (7.0, 11.0));
    }
}

#[test]
fn align_and_distribute_work_in_screen_directions() {
    let mut p = Project::default();
    for (x, y) in [(-20.0, -30.0), (-3.0, -10.0), (18.0, 20.0)] {
        p.add(part("LED 3mm (bare)"), Face::Front, x, y);
    }
    let all = [0, 1, 2];
    distribute(&mut p, &all, Axis::X);
    assert_eq!(p.items[1].u, -1.0);
    align(&mut p, &all, Align::Middle);
    assert!(p.items.iter().all(|i| i.v == -5.0));
    // On a side panel "horizontal" on screen is depth, not u.
    let mut p = Project::default();
    p.add(part("LED 3mm (bare)"), Face::Left, -10.0, 8.0);
    p.add(part("LED 3mm (bare)"), Face::Left, 10.0, 16.0);
    align(&mut p, &[0, 1], Align::CentreX);
    assert_eq!((p.items[0].v, p.items[1].v), (12.0, 12.0));
    assert_eq!((p.items[0].u, p.items[1].u), (-10.0, 10.0));
}

#[test]
fn side_panels_offer_guides_from_the_opposite_side() {
    use stompforge::arrange::{Source, targets};
    let p = Project::example();
    let at = |face| p.items.iter().position(|i| i.face == face).unwrap();
    let (left, right) = (at(Face::Left), at(Face::Right));
    let t = targets(&p, Face::Right, &[right]);
    let from_left: Vec<f64> = t.iter().filter(|t| t.source == Source::Item(left)).map(|t| t.at).collect();
    // Same place along the box, and the same depth down the right-hand side.
    assert_eq!(from_left, [p.enclosure.width / 2.0 + p.items[left].v, p.items[left].u]);
    assert!(!targets(&p, Face::Front, &[]).iter().any(|t| t.source == Source::Item(left)));
}

#[test]
fn parts_can_be_dragged_to_another_panel() {
    let mut p = Project::example();
    let e = p.enclosure.clone();
    let start = [(0, sheet_pos(&p, 0))];
    let goal = to_sheet(&e, Face::Top, -20.0, 15.0);
    move_to(&mut p, &start, Face::Top, goal.0 - start[0].1.0, goal.1 - start[0].1.1);
    let it = &p.items[0];
    assert_eq!((it.face, it.u.round(), it.v.round()), (Face::Top, -20.0, 15.0));
    // The grid counts from the panel, though its edge is at 59.75 mm.
    let near = to_sheet(&e, Face::Top, 10.2, 8.9);
    let (x, y, _) = snap_on(&e, Face::Top, near, &[], 0.5, 1.0);
    assert_eq!(from_sheet(&e, Face::Top, x, y), (10.0, 9.0));
}

#[test]
fn snapping_prefers_guides_to_the_grid() {
    let t = [Target { axis: Axis::X, at: 0.0, source: Source::Enclosure }, Target { axis: Axis::Y, at: 3.3, source: Source::Item(2) }];
    let (x, y, hits) = snap((0.8, 9.6), &t, 1.5, 1.0);
    assert_eq!((x, y), (0.0, 10.0));
    assert_eq!(hits.len(), 1);
    let (_, y, _) = snap((5.0, 3.9), &t, 1.5, 1.0);
    assert_eq!(y, 3.3);
}

#[test]
fn pcb_resizes_from_one_edge() {
    let b = Pcb { width: 40.0, length: 60.0, x: 0.0, y: 0.0 };
    let r = resize_pcb(b, (1, 0), (30.4, 0.0), 1.0);
    assert_eq!((r.width, r.x), (50.0, 5.0));
    assert_eq!((r.length, r.y), (60.0, 0.0));
}

#[test]
fn rotating_keeps_panels_and_can_be_undone_by_rotating_back() {
    let mut p = Project::example();
    let before = p.clone();
    rotate_enclosure(&mut p, 0.0);
    assert!(p.enclosure.turned && p.enclosure.width == before.enclosure.length);
    assert!(p.items.iter().zip(&before.items).all(|(a, b)| a.face == b.face));
    rotate_enclosure(&mut p, 0.0);
    assert_eq!(p.enclosure, before.enclosure);
    for (a, b) in p.items.iter().zip(&before.items) {
        assert!((a.u - b.u).abs() < 1e-9 && (a.v - b.v).abs() < 1e-9);
    }
}

#[test]
fn popular_templates_fit_a4_either_way_round() {
    for part in ["1590A", "1590B", "1590N1", "1590BB", "1590XX", "1590DD"] {
        let size = hammond(part);
        for e in [size.clone(), size.rotated()] {
            let name = format!("{} {}x{}", e.name, e.width, e.length);
            let d = drill_template(&Project { enclosure: e, ..Default::default() });
            let (w, h) = d.size;
            assert!((w <= 210.0 && h <= 297.0) || (w <= 297.0 && h <= 210.0), "{name}: {w}x{h}");
        }
    }
}

#[test]
fn sizes_follow_hammonds_table_smallest_first() {
    let all = enclosures();
    assert_eq!(all.len(), 35);
    assert!(all.windows(2).all(|p| p[0].volume() <= p[1].volume()));
    assert_eq!(all.first().unwrap().name, "Hammond 1590H");
    assert_eq!(all.last().unwrap().name, "Hammond 1590EE");
    let n1 = hammond("1590N1");
    assert_eq!(n1.name, "Hammond 1590N1 (125B)");
    assert_eq!(n1.overall(), (66.0, 121.0, 40.0));
    // The drilled face is within half a millimetre of the measured one.
    let bb = hammond("1590BB");
    assert!((bb.width - 91.4).abs() <= 0.5 && (bb.length - 116.9).abs() <= 0.5 && bb.depth == 30.0);
    assert_eq!(bb.rotated().pcb_max, Some((110.66, 85.16)));

    let mut p = Project::example();
    let too_big = |p: &Project| check(p).iter().any(|i| i.message.contains("Hammond's maximum"));
    assert!(!too_big(&p));
    p.pcb.as_mut().unwrap().width = 86.0;
    assert!(too_big(&p));
}

#[test]
fn library_sizes_can_be_changed_renamed_and_deleted() {
    let mut lib = Library::default();
    let count = lib.sizes().len();
    let mut e = hammond("1590B");
    let named = |lib: &Library, name: &str| lib.sizes().into_iter().find(|s| s.name == name);
    // Editing a built-in replaces it, stored portrait.
    e.depth = 28.0;
    lib.save(Some(&e.name.clone()), &e.rotated()).unwrap();
    assert_eq!(lib.sizes().len(), count);
    assert_eq!(named(&lib, &e.name), Some(e.clone()));
    // Renaming moves it; a clash is refused.
    let old = e.name.clone();
    e.name = "My 1590B".into();
    lib.save(Some(&old), &e).unwrap();
    assert!(!lib.contains(&old) && lib.contains("My 1590B"));
    assert!(lib.save(None, &e).is_err());
    lib.delete("My 1590B");
    assert_eq!(lib.sizes().len(), count - 1);
    lib.restore_built_in();
    assert_eq!(lib.sizes(), enclosures());
}

#[test]
fn stomp_files_are_compressed_and_round_trip() {
    let p = Project::example();
    let path = std::env::temp_dir().join(format!("stompforge-{}.stomp", std::process::id()));
    project_file::write(&path, &p).unwrap();
    // Saving again replaces the file.
    project_file::write(&path, &p).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    assert!(bytes.starts_with(&[0x1f, 0x8b]) && bytes.len() < serde_json::to_vec(&p).unwrap().len() / 2);
    assert_eq!(project_file::read(&path).unwrap(), p);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn old_json_and_bad_files() {
    let old = include_bytes!("../examples/example-1590bb.stomp");
    assert!(project_file::decode(old).is_ok());
    let json = serde_json::to_vec_pretty(&Project::example()).unwrap();
    assert_eq!(project_file::decode(&json).unwrap(), Project::example());
    assert!(project_file::decode(b"nonsense").is_err());
    assert!(project_file::decode(&old[..old.len() / 2]).is_err());
}

#[test]
fn print_pages_are_built_one_per_sheet_and_bound_into_one_pdf() {
    use stompforge::print::{Options, Paper, Sheet, pages, to_pdf};
    let mut p = Project::example();
    p.artwork = Some(Artwork {
        name: "a.svg".into(),
        svg: r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10" fill="#f00"/></svg>"##.into(),
        x: 0.0,
        y: 0.0,
        width: 30.0,
        aspect: 1.0,
        opacity: 0.5,
        locked: false,
        hidden: false,
        turns: 0,
        crop: None,
    });
    let mut o = Options { sheets: Sheet::ALL.to_vec(), artwork: true, paper: Paper::A4 };
    let mut r = Default::default();
    let built = pages(&p, &o, &mut r);
    assert_eq!(built.len(), Sheet::ALL.len());
    assert!(built.iter().all(|p| p.fits));
    // Half-strength red on white, in the middle of the face.
    let image = built[0].drawing.image.as_ref().unwrap();
    let middle = (image.pixels.1 / 2 * image.pixels.0 + image.pixels.0 / 2) as usize * 3;
    assert_eq!(&image.rgb[middle..middle + 3], [255, 128, 128]);
    let text = String::from_utf8_lossy(&to_pdf(&built)).into_owned();
    assert!(text.contains("/Count 5"));
    o.artwork = false;
    assert!(pages(&p, &o, &mut r)[0].drawing.image.is_none());

    // A long list runs on to a second page.
    for _ in 0..80 {
        p.add(p.items[0].part.clone(), Face::Front, 0.0, 0.0);
    }
    o.sheets = vec![Sheet::Positions];
    assert_eq!(pages(&p, &o, &mut r).len(), 2);
}

#[test]
fn big_templates_tile_onto_a4_with_matching_crosses() {
    use stompforge::print::{Options, Paper, Sheet, pages, to_pdf};
    use stompforge::raster::Renderer;
    let p = Project { enclosure: hammond("1590EE"), ..Default::default() };
    let o = Options { sheets: vec![Sheet::Drill], artwork: false, paper: Paper::A4 };
    let pgs = pages(&p, &o, &mut Renderer::default());
    assert!(pgs.len() > 1);
    assert!(pgs.iter().all(|g| g.fits && g.paper.0.min(g.paper.1) == 210.0));
    let a3 = Options { paper: Paper::A3, ..o };
    assert_eq!(pages(&p, &a3, &mut Renderer::default()).len(), 1);
    let pdf = to_pdf(&pgs);
    assert!(pdf.starts_with(b"%PDF"));
    if let Ok(out) = std::env::var("TILE_OUT") {
        std::fs::write(out, pdf).unwrap();
    }
}

#[test]
fn rotating_with_contents_keeps_everything_in_place_and_comes_back() {
    use stompforge::arrange::rotate_with_contents;
    let mut p = Project::example();
    p.labels.push(Label::new("Gain", Face::Front, 10.0, -30.0, 4.0));
    p.labels.push(Label::new("In", Face::Right, 5.0, 8.0, 3.0));
    let start = p.clone();
    rotate_with_contents(&mut p);
    // The jack that was on the right is now at the bottom, and the box is landscape.
    let jack = p.items.iter().find(|i| i.label == "J1").unwrap();
    assert_eq!(jack.face, Face::Bottom);
    assert!(p.enclosure.width > p.enclosure.length);
    assert!(p.items.iter().any(|i| i.face == Face::Left && i.label == "DC1") == false);
    assert_eq!(p.labels[1].face, Face::Bottom);
    // The text on the face turned with it.
    assert_eq!(p.labels[0].rotation, 90.0);
    // The fit checks do not change just because the box was turned.
    assert_eq!(check(&p).len(), check(&start).len());
    for _ in 0..3 {
        rotate_with_contents(&mut p);
    }
    let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
    for (a, b) in p.items.iter().zip(&start.items) {
        assert!(a.face == b.face && close(a.u, b.u) && close(a.v, b.v) && a.turns == b.turns, "{}", a.label);
    }
    assert!(p.labels.iter().zip(&start.labels).all(|(a, b)| a.face == b.face && close(a.u, b.u) && close(a.v, b.v) && close(a.rotation, b.rotation)));
    assert_eq!(p.enclosure, start.enclosure);
}

#[test]
fn text_turns_with_its_panel_and_is_checked() {
    assert_eq!(Label::new("A", Face::Top, 0.0, 5.0, 4.0).sheet_turn(), 180.0);
    assert_eq!(Label::new("A", Face::Left, 0.0, 5.0, 4.0).sheet_turn(), 90.0);
    assert_eq!(Label::new("A", Face::Right, 0.0, 5.0, 4.0).sheet_turn(), 270.0);
    let mut t = Label::new("A", Face::Right, 0.0, 5.0, 4.0);
    t.rotation = 90.0;
    assert_eq!(t.sheet_turn(), 0.0);
    // A turned label's box is taller than it is wide.
    let long = Label::new("LONG TEXT", Face::Left, 0.0, 5.0, 4.0);
    let (w, h) = long.sheet_extent();
    assert!(h > w);
    let mut p = Project::example();
    let before = check(&p).len();
    // On top of the first pot's hole.
    let pot = p.items[0].clone();
    p.labels.push(Label::new("Gain", Face::Front, pot.u, pot.v, 4.0));
    assert!(check(&p).iter().any(|i| i.message.contains("RV1") && !i.labels.is_empty()));
    p.text.show = false;
    assert_eq!(check(&p).len(), before);
    p.text.show = true;
    p.labels[0].u = 500.0;
    assert!(check(&p).iter().any(|i| i.message.contains("past the edge")));
}

#[test]
fn text_appears_on_the_drill_template_when_asked() {
    use stompforge::export::drill_template;
    let mut p = Project::example();
    let plain = drill_template(&p).prims.len();
    p.labels.push(Label::new("Drive", Face::Front, 0.0, 12.0, 4.0));
    let with = drill_template(&p).prims.len();
    assert!(with > plain);
    p.text.in_template = false;
    assert_eq!(drill_template(&p).prims.len(), plain);
    // Old project files have no text in them.
    let json = serde_json::to_string(&Project::example()).unwrap().replace(",\"labels\":[]", "");
    assert!(serde_json::from_str::<Project>(&json).is_ok());
}

#[test]
fn turned_artwork_is_drawn_turned_and_swaps_its_size() {
    use stompforge::raster::Renderer;
    let mut a = Artwork {
        name: "a.svg".into(),
        svg: r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20" fill="#f00"/></svg>"##.into(),
        x: 0.0,
        y: 0.0,
        width: 40.0,
        aspect: 0.5,
        opacity: 1.0,
        locked: false,
        hidden: false,
        turns: 0,
        crop: None,
    };
    let red_at = |a: &Artwork, dx: f64, dy: f64| {
        let img = Renderer::default().face(a, 100.0, 100.0).unwrap();
        let k = img.pixels.0 as f64 / 100.0;
        let (x, y) = (((50.0 + dx) * k) as usize, ((50.0 + dy) * k) as usize);
        let i = (y * img.pixels.0 as usize + x) * 3;
        img.rgb[i + 1] < 100
    };
    assert!(red_at(&a, 15.0, 0.0) && !red_at(&a, 0.0, 15.0));
    a.quarter();
    assert_eq!((a.width, a.height()), (20.0, 40.0));
    assert!(red_at(&a, 0.0, 15.0) && !red_at(&a, 15.0, 0.0));
    for _ in 0..3 {
        a.quarter();
    }
    assert_eq!((a.turns, a.width, a.height()), (0, 40.0, 20.0));
}

#[test]
fn trimming_artwork_keeps_its_scale_and_place_and_can_be_undone() {
    use stompforge::raster::Renderer;
    // A 100 x 50 picture with a 20 x 10 red box at (60, 30) to (80, 40).
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50"><rect x="60" y="30" width="20" height="10" fill="#f00"/></svg>"##;
    let mut r = Renderer::default();
    let whole = r.whole_size(svg).unwrap();
    let c = r.content_box(svg).unwrap();
    assert!((c.0 - 60.0).abs() < 0.01 && (c.2 - 20.0).abs() < 0.01 && (c.3 - 10.0).abs() < 0.01);
    let mut a = Artwork {
        name: "a.svg".into(), svg: svg.into(), x: 5.0, y: 5.0, width: 50.0, aspect: 0.5, opacity: 1.0,
        locked: false, hidden: false, turns: 0, crop: None,
    };
    a.show_part(whole, c);
    // Half a millimetre per unit: the box is now 10 x 5 mm, centred on the red patch.
    assert!((a.width - 10.0).abs() < 0.01 && (a.height() - 5.0).abs() < 0.01);
    assert!((a.x - (5.0 + (70.0 - 50.0) * 0.5)).abs() < 0.01 && (a.y - (5.0 + (35.0 - 25.0) * 0.5)).abs() < 0.01);
    // It is red all over the trimmed box on the face.
    let img = r.face(&a, 100.0, 100.0).unwrap();
    let k = img.pixels.0 as f64 / 100.0;
    let at = |dx: f64, dy: f64| {
        let i = ((((50.0 + a.y + dy) * k) as usize) * img.pixels.0 as usize + ((50.0 + a.x + dx) * k) as usize) * 3;
        img.rgb[i + 1] < 100
    };
    assert!(at(0.0, 0.0) && at(4.0, 2.0) && at(-4.0, -2.0) && !at(6.0, 0.0));
    a.show_part(whole, (0.0, 0.0, whole.0, whole.1));
    assert!(a.crop.is_none() && (a.width - 50.0).abs() < 1e-9 && (a.x - 5.0).abs() < 1e-9 && (a.y - 5.0).abs() < 1e-9);
    // Turned a quarter, the same trim still lands on the patch.
    a.quarter();
    a.show_part(whole, c);
    assert!((a.width - 5.0).abs() < 0.01 && (a.height() - 10.0).abs() < 0.01);
}
