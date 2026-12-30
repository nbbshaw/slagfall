//! Writes the simulation's messages as Godot dictionaries, straight from their fields. The
//! snapshot crosses over on every step, and grows with everything on the map, so this makes
//! nothing in between.

use std::cell::RefCell;
use std::fmt::Display;

use godot::prelude::*;
use serde::de::value::Error;
use serde::ser::{
    Error as _, Impossible, Serialize, SerializeMap, SerializeSeq, SerializeStruct, SerializeTuple,
    Serializer,
};

pub(crate) fn to_dictionaries<T: Serialize>(messages: &[T]) -> Array<VarDictionary> {
    let words = Words::default();
    messages
        .iter()
        .map(|message| write(message, &words))
        .collect()
}

pub(crate) fn to_dictionary(message: &impl Serialize) -> VarDictionary {
    write(message, &Words::default())
}

fn write(message: &impl Serialize, words: &Words) -> VarDictionary {
    message
        .serialize(Writer { words })
        .expect("a message holds only what Writer knows")
        .to()
}

/// The names in the code that were already made into Godot texts, such as those of fields.
/// Every crew has the same ones, and making a text costs more than finding it here. Lives no
/// longer than one call, because Godot must not close before its texts are gone.
#[derive(Default)]
struct Words(RefCell<Vec<(&'static str, Variant)>>);

impl Words {
    fn get(&self, word: &'static str) -> Variant {
        let mut known = self.0.borrow_mut();
        // The same name in two places in memory is only made twice.
        if let Some((_, text)) = known.iter().find(|(other, _)| std::ptr::eq(*other, word)) {
            return text.clone();
        }
        let text = word.to_variant();
        known.push((word, text.clone()));
        text
    }
}

#[derive(Clone, Copy)]
struct Writer<'a> {
    words: &'a Words,
}

fn unknown<T>(what: impl Display) -> Result<T, Error> {
    Err(Error::custom(format!("no message holds {what}")))
}

fn whole(number: impl TryInto<i64>) -> Result<Variant, Error> {
    match number.try_into() {
        Ok(number) => Ok(number.to_variant()),
        Err(_) => unknown("a number past the signed range"),
    }
}

impl<'a> Serializer for Writer<'a> {
    type Ok = Variant;
    type Error = Error;
    type SerializeSeq = List<'a>;
    type SerializeTuple = List<'a>;
    type SerializeTupleStruct = Impossible<Variant, Error>;
    type SerializeTupleVariant = Impossible<Variant, Error>;
    type SerializeMap = Fields<'a>;
    type SerializeStruct = Fields<'a>;
    type SerializeStructVariant = Impossible<Variant, Error>;

    fn serialize_bool(self, value: bool) -> Result<Variant, Error> {
        Ok(value.to_variant())
    }

    fn serialize_i8(self, value: i8) -> Result<Variant, Error> {
        whole(value)
    }

    fn serialize_i16(self, value: i16) -> Result<Variant, Error> {
        whole(value)
    }

    fn serialize_i32(self, value: i32) -> Result<Variant, Error> {
        whole(value)
    }

    fn serialize_i64(self, value: i64) -> Result<Variant, Error> {
        whole(value)
    }

    fn serialize_u8(self, value: u8) -> Result<Variant, Error> {
        whole(value)
    }

    fn serialize_u16(self, value: u16) -> Result<Variant, Error> {
        whole(value)
    }

    fn serialize_u32(self, value: u32) -> Result<Variant, Error> {
        whole(value)
    }

    fn serialize_u64(self, value: u64) -> Result<Variant, Error> {
        whole(value)
    }

    fn serialize_f32(self, _: f32) -> Result<Variant, Error> {
        unknown("a fraction")
    }

    fn serialize_f64(self, _: f64) -> Result<Variant, Error> {
        unknown("a fraction")
    }

    fn serialize_char(self, _: char) -> Result<Variant, Error> {
        unknown("a single letter")
    }

    fn serialize_str(self, value: &str) -> Result<Variant, Error> {
        Ok(value.to_variant())
    }

    fn serialize_bytes(self, _: &[u8]) -> Result<Variant, Error> {
        unknown("bytes")
    }

    fn serialize_none(self) -> Result<Variant, Error> {
        Ok(Variant::nil())
    }

    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> Result<Variant, Error> {
        value.serialize(self)
    }

    fn serialize_unit(self) -> Result<Variant, Error> {
        Ok(Variant::nil())
    }

    fn serialize_unit_struct(self, name: &'static str) -> Result<Variant, Error> {
        unknown(name)
    }

    fn serialize_unit_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
    ) -> Result<Variant, Error> {
        Ok(self.words.get(variant))
    }

    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        value: &T,
    ) -> Result<Variant, Error> {
        value.serialize(self)
    }

    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        name: &'static str,
        _: u32,
        _: &'static str,
        _: &T,
    ) -> Result<Variant, Error> {
        unknown(name)
    }

    fn serialize_seq(self, _: Option<usize>) -> Result<List<'a>, Error> {
        Ok(List {
            writer: self,
            items: VarArray::new(),
        })
    }

    /// Also for a list of a fixed length, such as a place of two numbers.
    fn serialize_tuple(self, size: usize) -> Result<List<'a>, Error> {
        self.serialize_seq(Some(size))
    }

    fn serialize_tuple_struct(
        self,
        name: &'static str,
        _: usize,
    ) -> Result<Self::SerializeTupleStruct, Error> {
        unknown(name)
    }

    fn serialize_tuple_variant(
        self,
        name: &'static str,
        _: u32,
        _: &'static str,
        _: usize,
    ) -> Result<Self::SerializeTupleVariant, Error> {
        unknown(name)
    }

    fn serialize_map(self, _: Option<usize>) -> Result<Fields<'a>, Error> {
        Ok(Fields {
            writer: self,
            key: Variant::nil(),
            dictionary: VarDictionary::new(),
        })
    }

    fn serialize_struct(self, _: &'static str, size: usize) -> Result<Fields<'a>, Error> {
        self.serialize_map(Some(size))
    }

    fn serialize_struct_variant(
        self,
        name: &'static str,
        _: u32,
        _: &'static str,
        _: usize,
    ) -> Result<Self::SerializeStructVariant, Error> {
        unknown(name)
    }
}

struct List<'a> {
    writer: Writer<'a>,
    items: VarArray,
}

impl SerializeSeq for List<'_> {
    type Ok = Variant;
    type Error = Error;

    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        self.items.push(&value.serialize(self.writer)?);
        Ok(())
    }

    fn end(self) -> Result<Variant, Error> {
        Ok(self.items.to_variant())
    }
}

impl SerializeTuple for List<'_> {
    type Ok = Variant;
    type Error = Error;

    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        SerializeSeq::serialize_element(self, value)
    }

    fn end(self) -> Result<Variant, Error> {
        SerializeSeq::end(self)
    }
}

struct Fields<'a> {
    writer: Writer<'a>,
    /// The one whose value comes next, in a map.
    key: Variant,
    dictionary: VarDictionary,
}

/// Events are maps, because their kind's fields stand beside their step.
impl SerializeMap for Fields<'_> {
    type Ok = Variant;
    type Error = Error;

    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<(), Error> {
        self.key = key.serialize(self.writer)?;
        // The game asks for every value by a name.
        if self.key.get_type() != VariantType::STRING {
            return unknown("a key that is not text");
        }
        Ok(())
    }

    fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        let value = value.serialize(self.writer)?;
        self.dictionary.set(&self.key, &value);
        Ok(())
    }

    fn end(self) -> Result<Variant, Error> {
        Ok(self.dictionary.to_variant())
    }
}

impl SerializeStruct for Fields<'_> {
    type Ok = Variant;
    type Error = Error;

    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), Error> {
        let value = value.serialize(self.writer)?;
        self.dictionary.set(&self.writer.words.get(key), &value);
        Ok(())
    }

    fn end(self) -> Result<Variant, Error> {
        Ok(self.dictionary.to_variant())
    }
}
