//! The forms. Every entry's inputs are declared here once: their names, titles, defaults, ranges
//! and when they show. The entries read their inputs through [`Params`], which checks each value
//! against its declaration, and `package/plugin.json` is written from the same declarations
//! (`cargo run --example manifest`), so the form SolidCraft draws and the checks the plugin makes
//! cannot drift apart.

use crate::Failure;
use serde_json::{json, Map, Value};

/// One choice of a dropdown.
#[derive(Clone, Debug)]
pub struct Opt {
    pub value: &'static str,
    pub title: &'static str,
    pub icon: Option<&'static str>,
}

pub const fn opt(value: &'static str, title: &'static str) -> Opt {
    Opt { value, title, icon: None }
}

#[derive(Clone, Debug)]
pub enum Ty {
    /// A number from `min` to `max`; `open` leaves `min` itself out.
    Num { default: f64, min: f64, max: f64, open: bool },
    Int { default: u32, min: u32, max: u32 },
    Choice { default: &'static str, options: Vec<Opt> },
    Flag { default: bool },
    /// Geometry picked in the viewport: exactly one of the kinds in `accept`.
    Pick { accept: &'static [&'static str] },
}

/// When a field shows. A field that does not show is left out of the run, so it takes its default.
#[derive(Clone, Debug)]
pub enum When {
    Is(&'static str, &'static str),
    OneOf(&'static str, &'static [&'static str]),
    NonZero(&'static str),
    On(&'static str),
    All(Vec<When>),
}

impl When {
    fn json(&self) -> Value {
        match self {
            When::Is(field, value) => json!({"field": field, "eq": value}),
            When::OneOf(field, values) => json!({"field": field, "in": values}),
            When::NonZero(field) => json!({"not": {"field": field, "eq": 0}}),
            When::On(field) => json!({"field": field, "eq": true}),
            When::All(all) => json!({"all": all.iter().map(When::json).collect::<Vec<_>>()}),
        }
    }

    /// Whether the condition holds for `values`, read as [`Params`] reads them.
    fn holds(&self, entry: &Entry, values: &Value, depth: u8) -> bool {
        let read = |key: &str| entry.field(key).map(|f| f.value(entry, values, depth + 1));
        match self {
            When::Is(field, value) => read(field).is_some_and(|v| v.as_str() == Some(value)),
            When::OneOf(field, among) => read(field).is_some_and(|v| v.as_str().is_some_and(|s| among.contains(&s))),
            When::NonZero(field) => read(field).is_some_and(|v| v.as_f64().is_some_and(|x| x != 0.0)),
            When::On(field) => read(field).is_some_and(|v| v.as_bool() == Some(true)),
            When::All(all) => all.iter().all(|w| w.holds(entry, values, depth)),
        }
    }

    /// `self` and `other` both.
    pub fn and(self, other: When) -> When {
        match self {
            When::All(mut all) => {
                all.push(other);
                When::All(all)
            }
            first => When::All(vec![first, other]),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Field {
    pub key: &'static str,
    pub title: &'static str,
    pub ty: Ty,
    pub help: &'static str,
    pub section: Option<&'static str>,
    pub when: Option<When>,
}

impl Field {
    fn new(key: &'static str, title: &'static str, ty: Ty) -> Field {
        Field { key, title, ty, help: "", section: None, when: None }
    }

    /// The text shown when the pointer rests on the field.
    pub fn help(mut self, help: &'static str) -> Field {
        self.help = help;
        self
    }

    /// Starts a section with this heading at this field.
    pub fn section(mut self, heading: &'static str) -> Field {
        self.section = Some(heading);
        self
    }

    pub fn when(mut self, when: When) -> Field {
        self.when = Some(match self.when.take() {
            Some(first) => first.and(when),
            None => when,
        });
        self
    }

    /// Another title for the same field.
    pub fn titled(mut self, title: &'static str) -> Field {
        self.title = title;
        self
    }

    /// Another default for the same field.
    pub fn starting(mut self, value: f64) -> Field {
        match &mut self.ty {
            Ty::Num { default, .. } => *default = value,
            Ty::Int { default, .. } => *default = value as u32,
            _ => {}
        }
        self
    }

    fn default(&self) -> Value {
        match &self.ty {
            Ty::Num { default, .. } => json!(default),
            Ty::Int { default, .. } => json!(default),
            Ty::Choice { default, .. } => json!(default),
            Ty::Flag { default } => json!(default),
            Ty::Pick { .. } => Value::Null,
        }
    }

    /// Whether the field shows for `values`. A field that does not show is not an input: the form
    /// leaves it out, and one given all the same (by a script, or kept from before an edit hid it)
    /// is not read.
    fn shows(&self, entry: &Entry, values: &Value, depth: u8) -> bool {
        // Conditions never loop; the depth only bounds a mistake.
        depth > 8 || self.when.as_ref().is_none_or(|w| w.holds(entry, values, depth))
    }

    /// The field's value: the one given, when the field shows and has one, else its default.
    fn value(&self, entry: &Entry, values: &Value, depth: u8) -> Value {
        match values.get(self.key).filter(|v| !v.is_null()) {
            Some(v) if self.shows(entry, values, depth) => v.clone(),
            _ => self.default(),
        }
    }

    /// The field's JSON Schema, without what places it in a form.
    pub(crate) fn base(&self) -> Value {
        let mut out = match &self.ty {
            Ty::Num { default, min, max, open } => {
                let mut v = json!({"type": "number", "title": self.title, "default": tidy(*default)});
                v[if *open { "exclusiveMinimum" } else { "minimum" }] = tidy(*min);
                if max.is_finite() {
                    v["maximum"] = tidy(*max);
                }
                v
            }
            Ty::Int { default, min, max } => json!({"type": "integer", "title": self.title, "default": default, "minimum": min, "maximum": max}),
            Ty::Choice { default, options } => {
                let one_of: Vec<Value> = options
                    .iter()
                    .map(|o| {
                        let mut v = json!({"const": o.value, "title": o.title});
                        if let Some(icon) = o.icon {
                            v["x-solidcraft-icon"] = json!(icon);
                        }
                        v
                    })
                    .collect();
                json!({"type": "string", "title": self.title, "default": default, "oneOf": one_of})
            }
            Ty::Flag { default } => json!({"type": "boolean", "title": self.title, "default": default}),
            Ty::Pick { accept } => json!({"type": "array", "title": self.title, "minItems": 1, "maxItems": 1, "x-solidcraft-selection": {"version": 1, "accept": accept}}),
        };
        if !self.help.is_empty() {
            out["description"] = json!(self.help);
        }
        out
    }

    /// What places the field in a form: its heading and its condition.
    pub(crate) fn placing(&self) -> Map<String, Value> {
        let mut out = Map::new();
        if let Some(heading) = self.section {
            out.insert("x-solidcraft-section".into(), json!(heading));
        }
        if let Some(when) = &self.when {
            out.insert("x-solidcraft-visible-when".into(), when.json());
        }
        out
    }
}

/// Whole numbers print without a fraction.
fn tidy(x: f64) -> Value {
    if x.fract() == 0.0 && x.abs() < 1e15 {
        json!(x as i64)
    } else {
        json!(x)
    }
}

pub fn num(key: &'static str, title: &'static str, default: f64, min: f64, max: f64) -> Field {
    Field::new(key, title, Ty::Num { default, min, max, open: false })
}

/// A number that must be more than `min`.
pub fn above(key: &'static str, title: &'static str, default: f64, min: f64, max: f64) -> Field {
    Field::new(key, title, Ty::Num { default, min, max, open: true })
}

pub fn int(key: &'static str, title: &'static str, default: u32, min: u32, max: u32) -> Field {
    Field::new(key, title, Ty::Int { default, min, max })
}

pub fn choice(key: &'static str, title: &'static str, default: &'static str, options: &[Opt]) -> Field {
    Field::new(key, title, Ty::Choice { default, options: options.to_vec() })
}

pub fn flag(key: &'static str, title: &'static str, default: bool) -> Field {
    Field::new(key, title, Ty::Flag { default })
}

pub fn pick(key: &'static str, title: &'static str, accept: &'static [&'static str]) -> Field {
    Field::new(key, title, Ty::Pick { accept })
}

/// The largest length a field takes, mm.
pub const FAR: f64 = 10_000.0;

/// One command of the plugin.
#[derive(Clone, Debug)]
pub struct Entry {
    pub name: &'static str,
    /// Its title in menus and on its form.
    pub title: &'static str,
    /// The short label under its own ribbon button.
    pub ribbon: &'static str,
    /// The ribbon button whose menu lists it.
    pub group: &'static str,
    pub icon: &'static str,
    /// A long job: up to ten minutes, with a progress row and no live preview.
    pub job: bool,
    /// Reads the design only (Edit gear, which opens another entry's form).
    pub read: bool,
    pub fields: Vec<Field>,
}

impl Entry {
    pub fn field(&self, key: &str) -> Option<&Field> {
        self.fields.iter().find(|f| f.key == key)
    }
}

/// An entry's inputs, checked against its declaration.
pub struct Params<'a> {
    entry: &'a Entry,
    values: &'a Value,
}

impl<'a> Params<'a> {
    /// Checks every input given against the entry's fields: its type, and its range or choices.
    /// Inputs the entry does not declare are left alone (Edit gear's `op`), and so is one whose
    /// field does not show, which is not read.
    pub fn check(entry: &'a Entry, values: &'a Value) -> Result<Params<'a>, Failure> {
        for field in &entry.fields {
            let Some(v) = values.get(field.key).filter(|v| !v.is_null()) else { continue };
            if !field.shows(entry, values, 0) {
                continue;
            }
            let refuse = |why: String| Err(Failure::Input(field.key, why));
            match &field.ty {
                Ty::Num { min, max, open, .. } => {
                    let Some(x) = v.as_f64().filter(|x| x.is_finite()) else { return refuse("must be a number".into()) };
                    let low = if *open { x > *min } else { x >= *min };
                    if !(low && x <= *max) {
                        let from = if *open { format!("more than {}", tidy(*min)) } else { format!("at least {}", tidy(*min)) };
                        return refuse(if max.is_finite() { format!("must be {from} and at most {}", tidy(*max)) } else { format!("must be {from}") });
                    }
                }
                Ty::Int { min, max, .. } => match whole(v) {
                    Some(x) if (*min..=*max).contains(&x) => {}
                    Some(_) => return refuse(format!("must be {min} to {max}")),
                    None => return refuse("must be a whole number".into()),
                },
                Ty::Choice { options, .. } => {
                    if !v.as_str().is_some_and(|s| options.iter().any(|o| o.value == s)) {
                        let all: Vec<&str> = options.iter().map(|o| o.value).collect();
                        return refuse(format!("must be one of: {}", all.join(", ")));
                    }
                }
                Ty::Flag { .. } => {
                    if !v.is_boolean() {
                        return refuse("must be true or false".into());
                    }
                }
                Ty::Pick { .. } => {
                    if !v.is_array() {
                        return refuse("must be a list of picks".into());
                    }
                }
            }
        }
        Ok(Params { entry, values })
    }

    fn field(&self, key: &str) -> &Field {
        self.entry.field(key).unwrap_or_else(|| panic!("{} has no input `{key}`", self.entry.name))
    }

    /// The input as given, when its field shows.
    fn read(&self, key: &str) -> Option<&Value> {
        let field = self.field(key);
        self.values.get(key).filter(|v| !v.is_null() && field.shows(self.entry, self.values, 0))
    }

    /// Whether the input was given (not left to its default).
    pub fn given(&self, key: &str) -> bool {
        self.read(key).is_some()
    }

    pub fn num(&self, key: &str) -> f64 {
        match (&self.field(key).ty, self.read(key).and_then(Value::as_f64)) {
            (_, Some(x)) => x,
            (Ty::Num { default, .. }, None) => *default,
            (Ty::Int { default, .. }, None) => f64::from(*default),
            _ => panic!("`{key}` is not a number"),
        }
    }

    pub fn int(&self, key: &str) -> u32 {
        match (&self.field(key).ty, self.read(key).and_then(whole)) {
            (_, Some(x)) => x,
            (Ty::Int { default, .. }, None) => *default,
            _ => panic!("`{key}` is not a whole number"),
        }
    }

    pub fn choice(&self, key: &str) -> &str {
        match (&self.field(key).ty, self.read(key).and_then(Value::as_str)) {
            (_, Some(s)) => s,
            (Ty::Choice { default, .. }, None) => default,
            _ => panic!("`{key}` is not a choice"),
        }
    }

    pub fn flag(&self, key: &str) -> bool {
        match (&self.field(key).ty, self.read(key).and_then(Value::as_bool)) {
            (_, Some(b)) => b,
            (Ty::Flag { default }, None) => *default,
            _ => panic!("`{key}` is not a flag"),
        }
    }

    /// An input the entry does not declare, as given.
    pub fn raw(&self, key: &str) -> Option<&Value> {
        self.values.get(key)
    }

    pub fn entry(&self) -> &Entry {
        self.entry
    }
}

/// A whole number: a JSON integer, or a number with no fraction (`20.0`), as JSON Schema counts
/// integers.
fn whole(v: &Value) -> Option<u32> {
    v.as_u64()
        .or_else(|| v.as_f64().filter(|x| x.fract() == 0.0 && *x >= 0.0 && *x <= f64::from(u32::MAX)).map(|x| x as u64))
        .and_then(|x| u32::try_from(x).ok())
}

pub const DESCRIPTION: &str = "Gears, gear pairs and gearboxes, each part a component: involute, bevel, worm, planetary and cycloidal gears, timing pulleys, sprockets, ratchets and Geneva drives, with bores, hubs and fits for 3D printing.";

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Entry {
        Entry {
            name: "sample",
            title: "Sample gear",
            ribbon: "Sample",
            group: "Gears",
            icon: "icons/spur.svg",
            job: false,
            read: false,
            fields: vec![
                int("teeth", "Teeth", 20, 6, 150),
                num("module", "Module (mm)", 2.0, 0.1, 50.0),
                above("thickness", "Face width (mm)", 10.0, 0.0, FAR),
                num("bore", "Bore (mm, 0 = none)", 0.0, 0.0, FAR),
                choice("bore_shape", "Bore shape", "round", &[opt("round", "Round"), opt("hex", "Hexagon")]).when(When::NonZero("bore")),
                flag("joints", "Joints", true).section("Options"),
            ],
        }
    }

    #[test]
    fn inputs_take_their_defaults_and_are_checked_against_their_fields() {
        let e = sample();
        let empty = json!({});
        let p = Params::check(&e, &empty).unwrap();
        assert_eq!((p.int("teeth"), p.num("module"), p.choice("bore_shape"), p.flag("joints")), (20, 2.0, "round", true));
        assert!(!p.given("teeth"));
        let given = json!({"teeth": 24.0, "module": 1.5, "bore": 8, "bore_shape": "hex", "joints": false, "op": "3"});
        let p = Params::check(&e, &given).unwrap();
        assert_eq!((p.int("teeth"), p.num("module"), p.choice("bore_shape"), p.flag("joints")), (24, 1.5, "hex", false));
        assert_eq!(p.raw("op"), Some(&json!("3")));
        for (bad, field) in [
            (json!({"teeth": 5}), "teeth"),
            (json!({"teeth": 20.5}), "teeth"),
            (json!({"teeth": "many"}), "teeth"),
            (json!({"module": 0.01}), "module"),
            (json!({"module": "big"}), "module"),
            (json!({"thickness": 0}), "thickness"),
            (json!({"bore": 8, "bore_shape": "star"}), "bore_shape"),
            (json!({"joints": 1}), "joints"),
        ] {
            match Params::check(&e, &bad) {
                Err(Failure::Input(f, _)) => assert_eq!(f, field, "{bad}"),
                other => panic!("{bad}: {:?}", other.map(|_| ())),
            }
        }
        let Err(Failure::Input(_, why)) = Params::check(&e, &json!({"thickness": 0})) else { panic!() };
        assert_eq!(why, "must be more than 0 and at most 10000");
    }

    #[test]
    fn an_input_whose_field_does_not_show_is_not_read() {
        // The bore's shape shows only with a bore: without one it is the default whatever is
        // given, as the form would send it, and is not checked.
        let e = sample();
        let hidden = json!({"bore_shape": "hex"});
        let p = Params::check(&e, &hidden).unwrap();
        assert_eq!(p.choice("bore_shape"), "round");
        assert!(!p.given("bore_shape"));
        assert!(Params::check(&e, &json!({"bore_shape": "star"})).is_ok());
        let shown = json!({"bore": 5, "bore_shape": "hex"});
        assert_eq!(Params::check(&e, &shown).unwrap().choice("bore_shape"), "hex");
    }
}
