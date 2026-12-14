//! The variable-font tables of `text/font/variation.ts`: `sfntTable`, the `fvar` axes and named
//! instances and the `name` records that spell them, and `namedInstanceVariations`, so a bundled
//! variable face draws at the instance its style key names, as HarfBuzz reads it in TS.

const WINDOWS_PLATFORM: u16 = 3;
const MAC_PLATFORM: u16 = 1;
const ENGLISH_US: u16 = 0x409;
const NAME_HEADER_SIZE: usize = 6;
const NAME_RECORD_SIZE: usize = 12;
const FVAR_HEADER_SIZE: usize = 16;
const AXIS_RECORD_SIZE: usize = 20;

fn u16_at(data: &[u8], offset: usize) -> Option<u16> {
    let bytes = data.get(offset..offset.checked_add(2)?)?;
    Some(u16::from_be_bytes([bytes[0], bytes[1]]))
}

fn u32_at(data: &[u8], offset: usize) -> Option<u32> {
    let bytes = data.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn i32_at(data: &[u8], offset: usize) -> Option<i32> {
    u32_at(data, offset).map(|value| value as i32)
}

/// A table's offset and length in an sfnt file.
#[derive(Clone, Copy, Debug)]
struct TableRange {
    offset: usize,
    length: usize,
}

/// `sfntTable(view, tag)`: the table's range, `None` when the file has none or it runs past the
/// file.
fn sfnt_table(data: &[u8], tag: &str) -> Option<TableRange> {
    if data.len() < 12 {
        return None;
    }
    let num_tables = usize::from(u16_at(data, 4)?);
    let wanted = tag.as_bytes();
    for index in 0..num_tables {
        let record = 12 + index * 16;
        if record + 16 > data.len() {
            return None;
        }
        if data.get(record..record + 4)? != wanted {
            continue;
        }
        let offset = usize::try_from(u32_at(data, record + 8)?).ok()?;
        let length = usize::try_from(u32_at(data, record + 12)?).ok()?;
        return (offset.checked_add(length)? <= data.len())
            .then_some(TableRange { offset, length });
    }
    None
}

/// `fontTableView(bytes, tag)` (`text/font/variation.ts`): the slice of `tag` in `data`, or
/// `None` when absent or out of bounds.
pub(crate) fn table_bytes<'a>(data: &'a [u8], tag: &str) -> Option<&'a [u8]> {
    let range = sfnt_table(data, tag)?;
    data.get(range.offset..range.offset + range.length)
}

/// `fixed(view, offset)`: a 16.16 fixed-point number.
fn fixed(data: &[u8], offset: usize) -> Option<f64> {
    i32_at(data, offset).map(|value| f64::from(value) / 65536.0)
}

/// `fontName(view, name, nameId)`: an entry of the `name` table, Windows UTF-16 English first.
fn font_name(data: &[u8], name: TableRange, name_id: u16) -> Option<String> {
    let end = name.offset.checked_add(name.length)?;
    if name.length < NAME_HEADER_SIZE {
        return None;
    }
    let count = usize::from(u16_at(data, name.offset + 2)?);
    let strings = name
        .offset
        .checked_add(usize::from(u16_at(data, name.offset + 4)?))?;
    if name.offset + NAME_HEADER_SIZE + count * NAME_RECORD_SIZE > end {
        return None;
    }
    let mut fallback: Option<String> = None;
    for index in 0..count {
        let record = name.offset + NAME_HEADER_SIZE + index * NAME_RECORD_SIZE;
        if u16_at(data, record + 6)? != name_id {
            continue;
        }
        let platform = u16_at(data, record)?;
        let language = u16_at(data, record + 4)?;
        let length = usize::from(u16_at(data, record + 8)?);
        let start = strings.checked_add(usize::from(u16_at(data, record + 10)?))?;
        if start + length > end {
            continue;
        }
        let bytes = data.get(start..start + length)?;
        if platform == WINDOWS_PLATFORM {
            let mut value = String::new();
            let mut index = 0;
            while index + 1 < length {
                value.push(
                    char::from_u32(u32::from(u16::from_be_bytes([
                        bytes[index],
                        bytes[index + 1],
                    ])))
                    .unwrap_or('\u{fffd}'),
                );
                index += 2;
            }
            if language == ENGLISH_US {
                return Some(value);
            }
            fallback.get_or_insert(value);
        } else if platform == MAC_PLATFORM {
            fallback.get_or_insert_with(|| {
                bytes
                    .iter()
                    .map(|byte| char::from(*byte))
                    .collect::<String>()
            });
        }
    }
    fallback
}

/// A variation axis of a font: its tag and its range.
#[derive(Clone, Debug, PartialEq)]
pub struct Axis {
    pub tag: String,
    pub min: f64,
    pub default: f64,
    pub max: f64,
}

/// The `fvar` table: axes, the offset of each named instance's record, and the `name` table.
struct VariationTable {
    axes: Vec<Axis>,
    instances: Vec<usize>,
    name: Option<TableRange>,
}

/// `variationTable(data)`.
fn variation_table(data: &[u8]) -> Option<VariationTable> {
    let fvar = sfnt_table(data, "fvar")?;
    if fvar.length < FVAR_HEADER_SIZE {
        return None;
    }
    let axes_offset = fvar
        .offset
        .checked_add(usize::from(u16_at(data, fvar.offset + 4)?))?;
    let axis_count = usize::from(u16_at(data, fvar.offset + 8)?);
    let axis_size = usize::from(u16_at(data, fvar.offset + 10)?);
    let instance_count = usize::from(u16_at(data, fvar.offset + 12)?);
    let instance_size = usize::from(u16_at(data, fvar.offset + 14)?);
    if axis_size < AXIS_RECORD_SIZE || instance_size < 4 + axis_count * 4 {
        return None;
    }
    let end = fvar.offset.checked_add(fvar.length)?;
    if axes_offset + axis_count * axis_size + instance_count * instance_size > end {
        return None;
    }
    let name = sfnt_table(data, "name");
    let mut axes = Vec::with_capacity(axis_count);
    for index in 0..axis_count {
        let axis = axes_offset + index * axis_size;
        let tag = String::from_utf8(data.get(axis..axis + 4)?.to_vec()).ok()?;
        axes.push(Axis {
            tag,
            min: fixed(data, axis + 4)?,
            default: fixed(data, axis + 8)?,
            max: fixed(data, axis + 12)?,
        });
    }
    let instances_offset = axes_offset + axis_count * axis_size;
    let instances = (0..instance_count)
        .map(|index| instances_offset + index * instance_size)
        .collect();
    Some(VariationTable {
        axes,
        instances,
        name,
    })
}

/// The `fvar` axes of a variable font, `None` for a static one.
pub fn axes_of(data: &[u8]) -> Option<Vec<Axis>> {
    Some(variation_table(data)?.axes)
}

/// A named instance's axis values.
pub fn instance_variations(data: &[u8], instance: usize) -> Option<Vec<(String, f64)>> {
    let table = variation_table(data)?;
    let mut out = Vec::with_capacity(table.axes.len());
    for (index, axis) in table.axes.iter().enumerate() {
        out.push((axis.tag.clone(), fixed(data, instance + 4 + index * 4)?));
    }
    Some(out)
}

/// `hasNamedInstance(data, style)`: the family's variable file names the style as an instance.
pub fn has_named_instance(data: &[u8], style: &str) -> bool {
    let Some(table) = variation_table(data) else {
        return false;
    };
    let Some(name) = table.name else {
        return false;
    };
    let requested = sg_font_style::style_spelling(style);
    table.instances.iter().any(|instance| {
        u16_at(data, *instance)
            .and_then(|id| font_name(data, name, id))
            .is_some_and(|instance_name| sg_font_style::style_spelling(&instance_name) == requested)
    })
}

/// `namedInstanceVariations(data, style)`: the named instance spelled like `style`, otherwise the
/// style's weight clamped to the `wght` axis; `None` for a static font.
pub fn named_instance_variations(data: &[u8], style: &str) -> Option<Vec<(String, f64)>> {
    let table = variation_table(data)?;
    let requested = sg_font_style::style_spelling(style);
    if let Some(name) = table.name {
        for instance in &table.instances {
            // `styleSpelling(fontName(view, name, view.getUint16(offset)))`
            if let Some(instance_name) = font_name(data, name, u16_at(data, *instance)?)
                && sg_font_style::style_spelling(&instance_name) == requested
            {
                return instance_variations(data, *instance);
            }
        }
    }
    let weight = table.axes.iter().find(|axis| axis.tag == "wght")?;
    let value = sg_font_style::style_to_weight(style);
    Some(vec![(
        "wght".to_owned(),
        value.min(weight.max).max(weight.min),
    )])
}
