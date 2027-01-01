//! The area around a point enclosed by lines and curves (V16, Fill region;
//! RustFig's own): the outlines are cut where they cross, ends that stop
//! short of another outline by less than a gap are joined to it, loose ends
//! are dropped, and the faces of what is left are traced. The answer is the
//! smallest face around the point, with the islands inside it as holes.

use crate::Point;
use std::collections::{BTreeSet, HashMap};

/// The most segments looked at: more is refused rather than slow.
pub const MAX_REGION_SEGMENTS: usize = 60_000;

/// An outline given to [`region_at`]: its points, whether it is closed, and
/// a tag (the caller's object index) reported back for the outlines that
/// bound the answer.
pub struct Outline {
    pub pts: Vec<Point>,
    pub closed: bool,
    pub tag: usize,
}

/// The enclosed area: the outer boundary, the holes, and the tags of the
/// outlines along them.
#[derive(Debug, Clone, PartialEq)]
pub struct Region {
    pub outer: Vec<Point>,
    pub holes: Vec<Vec<Point>>,
    pub tags: BTreeSet<usize>,
}

/// Why no region was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegionError {
    /// The point is not in an enclosed area.
    Open,
    /// More than [`MAX_REGION_SEGMENTS`] segments.
    TooMany,
}

struct Seg {
    a: Point,
    b: Point,
    tag: usize,
}

/// Twice the signed area (the shoelace sum).
fn signed_area2(pts: &[Point]) -> f64 {
    pts.iter()
        .zip(pts.iter().cycle().skip(1))
        .map(|(a, b)| a.cross(*b))
        .sum()
}

fn finite(p: Point) -> bool {
    p.x.is_finite() && p.y.is_finite()
}

/// The parameters (along `p`→`p2` and `q`→`q2`) where two segments cross,
/// ends included; parallel segments give none.
fn crossing(p: Point, p2: Point, q: Point, q2: Point) -> Option<(f64, f64)> {
    let r = p2 - p;
    let s = q2 - q;
    let d = r.cross(s);
    let scale = r.len() * s.len();
    if d.is_nan() || d.abs() <= 1e-12 * scale || scale == 0.0 {
        return None;
    }
    let qp = q - p;
    let t = qp.cross(s) / d;
    let u = qp.cross(r) / d;
    let e = 1e-9;
    ((-e..=1.0 + e).contains(&t) && (-e..=1.0 + e).contains(&u)).then_some((t.clamp(0.0, 1.0), u.clamp(0.0, 1.0)))
}

/// The nearest point to `p` on the segment `a`–`b`.
fn nearest_on(p: Point, a: Point, b: Point) -> Point {
    let ab = b - a;
    let l2 = ab.dot(ab);
    if l2 <= 1e-18 {
        return a;
    }
    a.lerp(b, ((p - a).dot(ab) / l2).clamp(0.0, 1.0))
}

/// Vertices closer than this (Fig units) are one.
const MERGE: f64 = 1.0 / 16.0;

fn key(p: Point) -> (i64, i64) {
    ((p.x / MERGE).round() as i64, (p.y / MERGE).round() as i64)
}

/// The region around `at`, or why there is none. `gap`: ends of open
/// outlines this close to another outline count as touching it.
pub fn region_at(outlines: &[Outline], at: Point, gap: f64) -> Result<Region, RegionError> {
    let gap = if gap.is_finite() { gap.clamp(0.0, 1.0e5) } else { 0.0 };
    // 1. Segments, and the loose ends of open outlines.
    let mut segs: Vec<Seg> = Vec::new();
    let mut ends: Vec<(Point, usize)> = Vec::new();
    for o in outlines {
        let pts: Vec<Point> = o.pts.iter().copied().filter(|p| finite(*p)).collect();
        if pts.len() < 2 {
            continue;
        }
        for w in pts.windows(2) {
            if let [a, b] = w {
                segs.push(Seg {
                    a: *a,
                    b: *b,
                    tag: o.tag,
                });
            }
        }
        let closes = o.closed && pts.len() > 2;
        if let (Some(first), Some(last)) = (pts.first(), pts.last()) {
            if closes {
                segs.push(Seg {
                    a: *last,
                    b: *first,
                    tag: o.tag,
                });
            } else {
                ends.push((*first, segs.len() - 1 - (pts.len() - 2)));
                ends.push((*last, segs.len() - 1));
            }
        }
        if segs.len() > MAX_REGION_SEGMENTS {
            return Err(RegionError::TooMany);
        }
    }
    // 2. Close the gaps: a loose end within `gap` of another segment is
    // joined to its nearest point there.
    if gap > 0.0 {
        let mut bridges = Vec::new();
        for (p, own) in &ends {
            let mut best: Option<(f64, Point, usize)> = None;
            for (i, s) in segs.iter().enumerate() {
                if i == *own {
                    continue;
                }
                let box_far = p.x < s.a.x.min(s.b.x) - gap
                    || p.x > s.a.x.max(s.b.x) + gap
                    || p.y < s.a.y.min(s.b.y) - gap
                    || p.y > s.a.y.max(s.b.y) + gap;
                if box_far {
                    continue;
                }
                let q = nearest_on(*p, s.a, s.b);
                let d = p.dist(q);
                if d <= gap && best.is_none_or(|b| d < b.0) {
                    best = Some((d, q, s.tag));
                }
            }
            if let Some((d, q, tag)) = best {
                if d > 1e-9 {
                    bridges.push(Seg { a: *p, b: q, tag });
                }
            }
        }
        segs.extend(bridges);
    }
    // 3. Cut the segments where they cross (a sweep along x).
    let mut cuts: Vec<Vec<(f64, Point)>> = segs.iter().map(|s| vec![(0.0, s.a), (1.0, s.b)]).collect();
    let mut order: Vec<usize> = (0..segs.len()).collect();
    let min_x = |s: &Seg| s.a.x.min(s.b.x);
    order.sort_by(|&i, &j| match (segs.get(i), segs.get(j)) {
        (Some(a), Some(b)) => min_x(a).total_cmp(&min_x(b)),
        _ => std::cmp::Ordering::Equal,
    });
    let mut crossings = 0usize;
    for (k, &i) in order.iter().enumerate() {
        let Some(s) = segs.get(i) else { continue };
        let max_x = s.a.x.max(s.b.x);
        let (y0, y1) = (s.a.y.min(s.b.y), s.a.y.max(s.b.y));
        for &j in order.iter().skip(k + 1) {
            let Some(o) = segs.get(j) else { continue };
            if min_x(o) > max_x {
                break;
            }
            if o.a.y.max(o.b.y) < y0 || o.a.y.min(o.b.y) > y1 {
                continue;
            }
            if let Some((t, u)) = crossing(s.a, s.b, o.a, o.b) {
                let p = s.a.lerp(s.b, t);
                if let Some(c) = cuts.get_mut(i) {
                    c.push((t, p));
                }
                if let Some(c) = cuts.get_mut(j) {
                    c.push((u, p));
                }
                crossings += 1;
                if crossings > MAX_REGION_SEGMENTS * 4 {
                    return Err(RegionError::TooMany);
                }
            }
        }
    }
    // 4. The graph: merged vertices, undirected edges without repeats.
    let mut vid: HashMap<(i64, i64), usize> = HashMap::new();
    let mut verts: Vec<Point> = Vec::new();
    let mut edges: BTreeSet<(usize, usize, usize)> = BTreeSet::new();
    let mut edge_tag: HashMap<(usize, usize), usize> = HashMap::new();
    for (i, mut c) in cuts.into_iter().enumerate() {
        let tag = segs.get(i).map_or(0, |s| s.tag);
        c.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut prev: Option<usize> = None;
        for (_, p) in c {
            let n = verts.len();
            let v = *vid.entry(key(p)).or_insert(n);
            if v == n {
                verts.push(p);
            }
            if let Some(u) = prev.filter(|u| *u != v) {
                let (a, b) = (u.min(v), u.max(v));
                edges.insert((a, b, 0));
                edge_tag.entry((a, b)).or_insert(tag);
            }
            prev = Some(v);
        }
    }
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); verts.len()];
    for (a, b, _) in &edges {
        if let Some(l) = adj.get_mut(*a) {
            l.push(*b);
        }
        if let Some(l) = adj.get_mut(*b) {
            l.push(*a);
        }
    }
    // 5. Drop loose ends, again and again.
    let mut stack: Vec<usize> = (0..verts.len())
        .filter(|v| adj.get(*v).is_some_and(|l| l.len() == 1))
        .collect();
    while let Some(v) = stack.pop() {
        let Some(&[u]) = adj.get(v).map(Vec::as_slice) else {
            continue;
        };
        if let Some(l) = adj.get_mut(v) {
            l.clear();
        }
        if let Some(l) = adj.get_mut(u) {
            l.retain(|w| *w != v);
            if l.len() == 1 {
                stack.push(u);
            }
        }
    }
    // 6. Trace the faces: outgoing edges sorted by angle; from u→v go on
    // with the edge before v→u in that order. Bounded faces come out with a
    // positive signed area, each piece's outer boundary negative.
    let angle = |u: usize, v: usize| -> f64 {
        match (verts.get(u), verts.get(v)) {
            (Some(a), Some(b)) => (b.y - a.y).atan2(b.x - a.x),
            _ => 0.0,
        }
    };
    for (u, l) in adj.iter_mut().enumerate() {
        l.sort_by(|&x, &y| angle(u, x).total_cmp(&angle(u, y)));
    }
    let mut used: std::collections::HashSet<(usize, usize)> = std::collections::HashSet::new();
    let mut faces: Vec<(Vec<usize>, f64)> = Vec::new();
    for u in 0..adj.len() {
        let outs = adj.get(u).cloned().unwrap_or_default();
        for v in outs {
            if used.contains(&(u, v)) {
                continue;
            }
            let mut cycle = Vec::new();
            let (mut a, mut b) = (u, v);
            let limit = edges.len() * 2 + 2;
            let mut closed = false;
            for _ in 0..limit {
                if !used.insert((a, b)) {
                    closed = a == u && b == v;
                    break;
                }
                cycle.push(a);
                let Some(around) = adj.get(b) else { break };
                let Some(pos) = around.iter().position(|w| *w == a) else {
                    break;
                };
                let n = around.len();
                let Some(&next) = around.get((pos + n - 1) % n) else {
                    break;
                };
                a = b;
                b = next;
            }
            if closed && cycle.len() >= 3 {
                let pts: Vec<Point> = cycle.iter().filter_map(|i| verts.get(*i).copied()).collect();
                let area = signed_area2(&pts);
                faces.push((cycle, area));
            }
        }
    }
    let pts_of = |c: &[usize]| -> Vec<Point> { c.iter().filter_map(|i| verts.get(*i).copied()).collect() };
    // 7. The smallest bounded face around the point.
    let Some((outer_cycle, _)) = faces
        .iter()
        .filter(|(c, a)| *a > 0.0 && crate::point_in_polygon(at, &pts_of(c)))
        .min_by(|x, y| x.1.total_cmp(&y.1))
    else {
        return Err(RegionError::Open);
    };
    let outer = pts_of(outer_cycle);
    // 8. Holes: the outer boundaries of the pieces inside it that do not
    // hold the point, leaving out those inside another hole.
    let candidates: Vec<Vec<usize>> = faces
        .iter()
        .filter(|(c, a)| {
            *a < 0.0 && {
                let p = pts_of(c);
                p.first().is_some_and(|q| crate::point_in_polygon(*q, &outer))
                    && c.first().is_some_and(|v| !outer_cycle.contains(v))
                    && !crate::point_in_polygon(at, &p)
            }
        })
        .map(|(c, _)| c.clone())
        .collect();
    let mut holes: Vec<Vec<usize>> = Vec::new();
    for (i, c) in candidates.iter().enumerate() {
        let first = pts_of(c).first().copied();
        let nested = candidates.iter().enumerate().any(|(j, d)| {
            j != i
                && c.first().is_some_and(|v| !d.contains(v))
                && first.is_some_and(|q| crate::point_in_polygon(q, &pts_of(d)))
        });
        if !nested {
            holes.push(c.clone());
        }
    }
    let mut tags = BTreeSet::new();
    for c in std::iter::once(outer_cycle).chain(holes.iter()) {
        for (a, b) in c.iter().zip(c.iter().cycle().skip(1)) {
            if let Some(t) = edge_tag.get(&((*a).min(*b), (*a).max(*b))) {
                tags.insert(*t);
            }
        }
    }
    Ok(Region {
        outer,
        holes: holes.iter().map(|c| pts_of(c)).collect(),
        tags,
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64, tag: usize) -> Outline {
        Outline {
            pts: vec![
                Point::new(x0, y0),
                Point::new(x1, y0),
                Point::new(x1, y1),
                Point::new(x0, y1),
            ],
            closed: true,
            tag,
        }
    }

    fn line(a: (f64, f64), b: (f64, f64), tag: usize) -> Outline {
        Outline {
            pts: vec![Point::new(a.0, a.1), Point::new(b.0, b.1)],
            closed: false,
            tag,
        }
    }

    fn area(pts: &[Point]) -> f64 {
        signed_area2(pts).abs() / 2.0
    }

    #[test]
    fn inside_a_box() {
        let r = region_at(&[rect(0.0, 0.0, 100.0, 100.0, 7)], Point::new(50.0, 50.0), 0.0).unwrap();
        assert_eq!(area(&r.outer), 10_000.0);
        assert!(r.holes.is_empty());
        assert_eq!(r.tags, BTreeSet::from([7]));
        assert_eq!(
            region_at(&[rect(0.0, 0.0, 100.0, 100.0, 7)], Point::new(150.0, 50.0), 0.0),
            Err(RegionError::Open)
        );
    }

    #[test]
    fn two_overlapping_boxes_give_the_pieces() {
        let o = [rect(0.0, 0.0, 100.0, 100.0, 0), rect(50.0, 50.0, 150.0, 150.0, 1)];
        let mid = region_at(&o, Point::new(75.0, 75.0), 0.0).unwrap();
        assert_eq!(area(&mid.outer), 2500.0);
        let left = region_at(&o, Point::new(25.0, 25.0), 0.0).unwrap();
        assert_eq!(area(&left.outer), 7500.0);
    }

    #[test]
    fn an_island_is_a_hole_and_its_own_island_is_not() {
        let o = [
            rect(0.0, 0.0, 300.0, 300.0, 0),
            rect(100.0, 100.0, 200.0, 200.0, 1),
            rect(140.0, 140.0, 160.0, 160.0, 2),
        ];
        let r = region_at(&o, Point::new(50.0, 50.0), 0.0).unwrap();
        assert_eq!(area(&r.outer), 90_000.0);
        assert_eq!(r.holes.len(), 1);
        assert_eq!(area(&r.holes[0]), 10_000.0);
        assert_eq!(r.tags, BTreeSet::from([0, 1]));
        // Inside the ring between the island and its island.
        let ring = region_at(&o, Point::new(120.0, 120.0), 0.0).unwrap();
        assert_eq!(area(&ring.outer), 10_000.0);
        assert_eq!(ring.holes.len(), 1);
    }

    #[test]
    fn crossing_lines_with_loose_ends_and_a_small_gap() {
        // A triangle of three lines that overshoot each other.
        let o = [
            line((-20.0, 0.0), (120.0, 0.0), 0),
            line((100.0, -20.0), (100.0, 120.0), 1),
            line((-10.0, -10.0), (110.0, 110.0), 2),
        ];
        let r = region_at(&o, Point::new(80.0, 20.0), 0.0).unwrap();
        assert!((area(&r.outer) - 5000.0).abs() < 1e-6, "{}", area(&r.outer));
        // A square with one side 5 units short: closed with a gap of 10.
        let o = [
            line((0.0, 0.0), (100.0, 0.0), 0),
            line((100.0, 0.0), (100.0, 100.0), 0),
            line((100.0, 100.0), (0.0, 100.0), 0),
            line((0.0, 100.0), (0.0, 5.0), 0),
        ];
        assert_eq!(region_at(&o, Point::new(50.0, 50.0), 0.0), Err(RegionError::Open));
        let r = region_at(&o, Point::new(50.0, 50.0), 10.0).unwrap();
        assert!((area(&r.outer) - 10_000.0).abs() < 1.0, "{}", area(&r.outer));
    }

    #[test]
    fn hostile_input_is_refused_or_ignored() {
        let nan = Outline {
            pts: vec![Point::new(f64::NAN, 0.0), Point::new(1.0, f64::INFINITY)],
            closed: true,
            tag: 0,
        };
        assert_eq!(
            region_at(&[nan], Point::new(0.0, 0.0), f64::NAN),
            Err(RegionError::Open)
        );
        assert_eq!(region_at(&[], Point::new(0.0, 0.0), 5.0), Err(RegionError::Open));
    }
}
