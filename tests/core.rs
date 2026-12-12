use stompforge::check::{check, overlap, Severity};
use stompforge::export::*;
use stompforge::model::*;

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
    assert_eq!(export_all(&p, &dir).unwrap().len(), 7);
    let pdf = std::fs::read(dir.join("drill-template.pdf")).unwrap();
    assert!(pdf.starts_with(b"%PDF") && pdf.ends_with(b"%%EOF\n"));
    std::fs::remove_dir_all(dir).unwrap();
}
