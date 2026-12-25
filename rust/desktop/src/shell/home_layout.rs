//! Where the files of Home lie, apart from the window: their own frames on a time line, newest first, or as tiles by
//! month when they are many; and the file whose name comes nearest to a search that found none.

/// The size Home has, in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub width: f32,
    pub height: f32,
}

/// What of a file decides its place: the sizes of its frames, and the words of its day or month.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shape {
    pub frames: Vec<(f32, f32)>,
    pub day: String,
    pub missing: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place {
    /// All of the file's pictures together.
    pub all: Rect,
    /// Each frame, from the corner of `all`.
    pub frames: Vec<Rect>,
    /// The newest file, shown large.
    pub large: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub x: f32,
    pub text: String,
    /// How many files a month has.
    pub count: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    pub places: Vec<Place>,
    pub marks: Vec<Mark>,
    pub width: f32,
}

const EDGE: f32 = 64.0;
const FRAME_GAP: f32 = 14.0;
/// The top of the pictures under a large and under a small name.
const LARGE_TOP: f32 = 206.0;
const TOP: f32 = 176.0;
/// The least room of the large name.
const LARGE_NAME: f32 = 300.0;
/// A name with its line, between two files of one column.
const NAME: f32 = 96.0;
/// The time line stands this far above the bottom edge, which leaves the dock its room.
const RULER: f32 = 136.0;
pub const TILE: (f32, f32) = (54.0, 56.0);
const TILE_GAP: f32 = 8.0;
/// More files than this start as tiles.
pub const MANY: usize = 48;

pub fn ruler_y(area: Area) -> f32 {
    area.height - RULER
}

/// The files on the time line: the first with up to three frames beside each other, the rest in columns of at most
/// two, a new column for each day.
pub fn timeline(files: &[Shape], area: Area) -> Layout {
    let floor = ruler_y(area);
    let mut layout = Layout::default();
    let mut x = EDGE;
    let mut day: Option<&str> = None;
    let mark = |marks: &mut Vec<Mark>, x: f32, text: &str| {
        marks.push(Mark {
            x,
            text: text.to_owned(),
            count: 0,
        });
    };
    let mut rest = files;
    // One that moved has no frames to show large.
    if let Some((first, others)) = files.split_first().filter(|(first, _)| !first.missing) {
        let place = large_place(first, x, floor - 38.0 - LARGE_TOP, area.width);
        mark(&mut layout.marks, x, &first.day);
        day = Some(&first.day);
        x += place.all.width.max(LARGE_NAME) + 50.0;
        layout.places.push(place);
        rest = others;
    }
    let room = floor - 16.0 - TOP;
    let paired = room >= 400.0;
    let mut at = 0;
    while at < rest.len() {
        let pair = paired && at + 1 < rest.len() && rest[at].day == rest[at + 1].day;
        let column = &rest[at..at + 1 + usize::from(pair)];
        let width = column.iter().map(column_width).fold(0.0, f32::max);
        if day != Some(column[0].day.as_str()) {
            day = Some(&column[0].day);
            mark(&mut layout.marks, x, &column[0].day);
        }
        let upper = if pair { (room - NAME) * 0.706 } else { room };
        let first = small_place(&column[0], x, TOP, width, upper);
        if let Some(second) = column.get(1) {
            // The lower file goes up where the upper one is short.
            let top = first.all.y + first.all.height + NAME;
            let second = small_place(second, x, top, width, floor - 16.0 - top);
            layout.places.push(first);
            layout.places.push(second);
        } else {
            layout.places.push(first);
        }
        x += width + 62.0;
        at += column.len();
    }
    layout.width = (x - 62.0 + EDGE).max(area.width);
    layout
}

fn large_place(file: &Shape, x: f32, height: f32, width: f32) -> Place {
    let height = height.max(120.0);
    let frames: Vec<(f32, f32)> = shapes(file).into_iter().take(3).collect();
    let scaled: Vec<(f32, f32)> = frames
        .iter()
        .map(|(w, h)| {
            // A tall page shows its top.
            let shown = (w * height / h).max(height * 0.45);
            (shown, height)
        })
        .collect();
    let gaps = FRAME_GAP * (scaled.len() as f32 - 1.0);
    let total: f32 = scaled.iter().map(|(w, _)| w).sum();
    let limit = (width * 0.58).max(240.0) - gaps;
    let by = (limit / total).min(1.0);
    let mut at = 0.0;
    let frames: Vec<Rect> = scaled
        .iter()
        .map(|(w, h)| {
            let frame = Rect {
                x: at,
                y: 0.0,
                width: w * by,
                height: h * by,
            };
            at += frame.width + FRAME_GAP;
            frame
        })
        .collect();
    Place {
        all: Rect {
            x,
            y: LARGE_TOP,
            width: at - FRAME_GAP,
            height: height * by,
        },
        frames,
        large: true,
    }
}

fn shapes(file: &Shape) -> Vec<(f32, f32)> {
    let known: Vec<(f32, f32)> = file
        .frames
        .iter()
        .copied()
        .filter(|(w, h)| *w >= 1.0 && *h >= 1.0)
        .collect();
    if known.is_empty() {
        vec![(4.0, 3.0)]
    } else {
        known
    }
}

fn column_width(file: &Shape) -> f32 {
    let (w, h) = shapes(file)[0];
    if file.missing || w > h * 1.25 {
        330.0
    } else {
        250.0
    }
}

fn small_place(file: &Shape, x: f32, y: f32, width: f32, room: f32) -> Place {
    let (w, h) = shapes(file)[0];
    let height = if file.missing {
        140.0
    } else {
        (width * h / w).min(room).max(60.0)
    };
    let frame = Rect {
        x: 0.0,
        y: 0.0,
        width,
        height,
    };
    Place {
        all: Rect {
            x,
            y,
            width,
            height,
        },
        frames: vec![frame],
        large: false,
    }
}

/// The drafts and what was picked: pictures of one height in rows, their names under them.
pub fn wall(files: &[Shape], area: Area) -> Layout {
    let room = area.width - 2.0 * EDGE;
    let row = if area.height >= 760.0 { 250.0 } else { 180.0 };
    let (mut x, mut y, mut end) = (0.0, LARGE_TOP, 0.0f32);
    let mut layout = Layout::default();
    for file in files {
        let (w, h) = shapes(file)[0];
        let width = if file.missing {
            330.0f32.min(room)
        } else {
            (row * w / h).clamp(120.0, 420.0f32.min(room))
        };
        if x > 0.0 && x + width > room {
            x = 0.0;
            y += row + 58.0;
        }
        layout.places.push(Place {
            all: Rect {
                x: EDGE + x,
                y,
                width,
                height: row,
            },
            frames: vec![Rect {
                x: 0.0,
                y: 0.0,
                width,
                height: row,
            }],
            large: false,
        });
        end = end.max(EDGE + x + width);
        x += width + 30.0;
    }
    layout.width = area.width.max(end);
    layout
}

/// Many files as tiles, a block for each month.
pub fn tiles(files: &[Shape], area: Area) -> Layout {
    let top = 172.0;
    let step = (TILE.0 + TILE_GAP, TILE.1 + TILE_GAP);
    let rows = (((ruler_y(area) - 16.0 - top + TILE_GAP) / step.1).floor() as usize).max(1);
    let mut layout = Layout::default();
    let mut x = EDGE;
    let mut at = 0;
    while at < files.len() {
        let count = files[at..]
            .iter()
            .take_while(|file| file.day == files[at].day)
            .count();
        let square = (count as f32).sqrt().ceil() as usize;
        let columns = square.max(count.div_ceil(rows)).max(count.min(5)).max(1);
        layout.marks.push(Mark {
            x,
            text: files[at].day.clone(),
            count,
        });
        for index in 0..count {
            let all = Rect {
                x: x + (index % columns) as f32 * step.0,
                y: top + (index / columns) as f32 * step.1,
                width: TILE.0,
                height: TILE.1,
            };
            layout.places.push(Place {
                all,
                frames: vec![Rect {
                    x: 0.0,
                    y: 0.0,
                    ..all
                }],
                large: false,
            });
        }
        x += (columns as f32 * step.0 - TILE_GAP).max(190.0) + 38.0;
        at += count;
    }
    layout.width = (x - 38.0 + EDGE).max(area.width);
    layout
}

/// The name nearest to `query`, when it is near enough to be a slip of the fingers.
pub fn nearest<'a>(query: &str, names: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let query: Vec<char> = query.trim().to_lowercase().chars().collect();
    if query.is_empty() {
        return None;
    }
    names
        .into_iter()
        .filter_map(|name| {
            let lower = name.to_lowercase();
            let stem = lower
                .rsplit_once('.')
                .map_or(lower.as_str(), |(stem, _)| stem);
            // The whole name, or one of its words.
            let words = std::iter::once(stem).chain(stem.split([' ', '-', '_']));
            let steps = words
                .map(|word| distance(&query, &word.chars().collect::<Vec<char>>()))
                .min()?;
            (steps <= (query.len() / 3).max(1)).then_some((steps, name))
        })
        .min_by_key(|(steps, _)| *steps)
        .map(|(_, name)| name)
}

/// How many letters to put in, take out or change to get from one word to the other.
fn distance(a: &[char], b: &[char]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, from) in a.iter().enumerate() {
        let mut corner = row[0];
        row[0] = i + 1;
        for (j, to) in b.iter().enumerate() {
            let change = corner + usize::from(from != to);
            corner = row[j + 1];
            row[j + 1] = change.min(row[j] + 1).min(corner + 1);
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESK: Area = Area {
        width: 1440.0,
        height: 900.0,
    };

    fn file(frames: &[(f32, f32)], day: &str) -> Shape {
        Shape {
            frames: frames.to_vec(),
            day: day.to_owned(),
            missing: false,
        }
    }

    fn overlaps(a: &Rect, b: &Rect) -> bool {
        a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
    }

    #[test]
    fn the_newest_file_shows_three_frames_as_drawn() {
        let phone = (250.0, 520.0);
        let layout = timeline(&[file(&[phone; 4], "Today")], DESK);
        let place = &layout.places[0];
        assert!(place.large);
        assert_eq!(place.frames.len(), 3);
        assert_eq!(
            (place.all.x, place.all.y, place.all.height),
            (64.0, 206.0, 520.0)
        );
        assert_eq!(place.frames[1].x, 264.0);
        assert_eq!(
            layout.marks,
            [Mark {
                x: 64.0,
                text: "Today".into(),
                count: 0
            }]
        );
    }

    #[test]
    fn a_column_holds_two_files_of_one_day() {
        let files = [
            file(&[(390.0, 844.0)], "Today"),
            file(&[(250.0, 336.0)], "Yesterday"),
            file(&[(400.0, 400.0)], "Yesterday"),
            file(&[(1440.0, 900.0)], "Tuesday"),
        ];
        let layout = timeline(&files, DESK);
        let [_, a, b, c] = &layout.places[..] else {
            panic!("four places")
        };
        assert_eq!(a.all.x, b.all.x);
        assert!(
            b.all.y >= a.all.y + a.all.height + 80.0,
            "room for the name"
        );
        assert!(c.all.x > a.all.x);
        assert_eq!(layout.marks.len(), 3);
        for place in &layout.places {
            assert!(place.all.y + place.all.height <= ruler_y(DESK));
        }
    }

    #[test]
    fn a_small_window_has_one_file_in_a_column_and_cuts_nothing() {
        let small = Area {
            width: 900.0,
            height: 600.0,
        };
        let files: Vec<Shape> = (0..6).map(|_| file(&[(390.0, 844.0)], "Today")).collect();
        for layout in [timeline(&files, small), tiles(&files, small)] {
            for place in &layout.places {
                assert!(place.all.y + place.all.height <= ruler_y(small));
            }
        }
    }

    #[test]
    fn nothing_lies_over_anything() {
        let sizes = [
            (390.0, 844.0),
            (1440.0, 900.0),
            (500.0, 500.0),
            (100.0, 4000.0),
            (4000.0, 50.0),
        ];
        let files: Vec<Shape> = (0..200)
            .map(|at| file(&[sizes[at % 5]], ["Today", "Dec", "Nov"][at / 80]))
            .collect();
        for layout in [
            timeline(&files, DESK),
            tiles(&files, DESK),
            wall(&files, DESK),
        ] {
            assert_eq!(layout.places.len(), 200);
            for (at, a) in layout.places.iter().enumerate() {
                for b in &layout.places[at + 1..] {
                    assert!(!overlaps(&a.all, &b.all), "{a:?} {b:?}");
                }
            }
        }
    }

    #[test]
    fn tiles_count_each_month() {
        let mut files = vec![file(&[], "This week"); 9];
        files.extend(vec![file(&[], "December"); 46]);
        let layout = tiles(&files, DESK);
        let counts: Vec<usize> = layout.marks.iter().map(|mark| mark.count).collect();
        assert_eq!(counts, [9, 46]);
        assert_eq!(
            layout.places[7].all.x, layout.places[2].all.x,
            "five beside each other"
        );
        assert_eq!(
            layout.places[9 + 7].all.x,
            layout.places[9].all.x,
            "seven, as drawn"
        );
    }

    #[test]
    fn no_files_need_no_room() {
        assert_eq!(timeline(&[], DESK).places, []);
        assert_eq!(tiles(&[], DESK).width, 1440.0);
    }

    #[test]
    fn a_slip_of_the_fingers_finds_the_name() {
        let names = ["Pasar Malam.fig", "Kopi Senja.fig", "Island icons.fig"];
        assert_eq!(nearest("kopii", names), Some("Kopi Senja.fig"));
        assert_eq!(nearest("pasar malm", names), Some("Pasar Malam.fig"));
        assert_eq!(nearest("bluetooth", names), None);
        assert_eq!(nearest("  ", names), None);
    }
}
