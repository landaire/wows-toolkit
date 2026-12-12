//! Text that draw commands repeat frame after frame, such as player and ship
//! names, held once and shared by every frame that shows it.

use std::borrow::Borrow;
use std::collections::HashSet;
use std::fmt;
use std::ops::Deref;
use std::sync::Arc;
use std::sync::LazyLock;

/// Immutable text shared between draw commands. Cloning it copies a pointer,
/// not the text.
///
/// One pointer wide rather than a pointer and a length, since it sits in
/// [`crate::draw_command::DrawCommand`] variants a frame holds hundreds of.
///
/// Archived as a plain string, so a frame archives the same as it would with
/// an owned `String` in its place.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SharedText(Arc<Box<str>>);

impl SharedText {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The empty text, one copy for every command that carries none.
impl Default for SharedText {
    fn default() -> Self {
        static EMPTY: LazyLock<SharedText> = LazyLock::new(|| SharedText(Arc::new(Box::default())));
        EMPTY.clone()
    }
}

impl Deref for SharedText {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

impl AsRef<str> for SharedText {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl Borrow<str> for SharedText {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SharedText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

impl fmt::Display for SharedText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.as_str(), f)
    }
}

impl From<String> for SharedText {
    fn from(text: String) -> Self {
        Self(Arc::new(text.into_boxed_str()))
    }
}

impl From<&str> for SharedText {
    fn from(text: &str) -> Self {
        Self(Arc::new(Box::from(text)))
    }
}

impl From<std::borrow::Cow<'_, str>> for SharedText {
    fn from(text: std::borrow::Cow<'_, str>) -> Self {
        Self(Arc::new(text.into_owned().into_boxed_str()))
    }
}

impl PartialEq<str> for SharedText {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<&str> for SharedText {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl PartialEq<String> for SharedText {
    fn eq(&self, other: &String) -> bool {
        self.as_str() == *other
    }
}

/// Hands out one [`SharedText`] per distinct text, so the frames that repeat
/// a label share one copy of it.
#[derive(Default)]
pub struct TextInterner(HashSet<SharedText>);

impl TextInterner {
    pub fn intern(&mut self, text: &str) -> SharedText {
        if let Some(shared) = self.0.get(text) {
            return shared.clone();
        }
        let shared = SharedText::from(text);
        self.0.insert(shared.clone());
        shared
    }
}

#[cfg(feature = "rkyv")]
mod archive {
    use rkyv::Archive;
    use rkyv::Deserialize;
    use rkyv::Place;
    use rkyv::Serialize;
    use rkyv::rancor::Fallible;
    use rkyv::rancor::Source;
    use rkyv::ser::Writer;
    use rkyv::string::ArchivedString;
    use rkyv::string::StringResolver;

    use super::SharedText;

    impl Archive for SharedText {
        type Archived = ArchivedString;
        type Resolver = StringResolver;

        fn resolve(&self, resolver: StringResolver, out: Place<ArchivedString>) {
            ArchivedString::resolve_from_str(self.as_str(), resolver, out);
        }
    }

    impl<S> Serialize<S> for SharedText
    where
        S: Fallible + Writer + ?Sized,
        S::Error: Source,
    {
        fn serialize(&self, serializer: &mut S) -> Result<StringResolver, S::Error> {
            ArchivedString::serialize_from_str(self.as_str(), serializer)
        }
    }

    impl<D: Fallible + ?Sized> Deserialize<SharedText, D> for ArchivedString {
        fn deserialize(&self, _: &mut D) -> Result<SharedText, D::Error> {
            Ok(SharedText::from(self.as_str()))
        }
    }
}

#[cfg(all(test, feature = "rkyv"))]
mod tests {
    use super::SharedText;

    #[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)]
    struct Owned {
        name: String,
        tag: Option<String>,
        keys: Vec<String>,
    }

    #[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)]
    struct Shared {
        name: SharedText,
        tag: Option<SharedText>,
        keys: Vec<SharedText>,
    }

    #[test]
    fn archives_the_same_bytes_as_an_owned_string() {
        let long = "a name longer than the inline capacity of an archived string";
        let owned =
            Owned { name: long.to_owned(), tag: Some("TAG".to_owned()), keys: vec!["k".to_owned(), long.to_owned()] };
        let shared = Shared {
            name: SharedText::from(long),
            tag: Some(SharedText::from("TAG")),
            keys: vec![SharedText::from("k"), SharedText::from(long)],
        };

        let owned_bytes = rkyv::to_bytes::<rkyv::rancor::Error>(&owned).unwrap();
        let shared_bytes = rkyv::to_bytes::<rkyv::rancor::Error>(&shared).unwrap();
        assert_eq!(owned_bytes.as_slice(), shared_bytes.as_slice());

        let read = rkyv::from_bytes::<Shared, rkyv::rancor::Error>(&owned_bytes).unwrap();
        assert_eq!(read.name, long);
        assert_eq!(read.tag.as_deref(), Some("TAG"));
        assert_eq!(read.keys, ["k", long]);
    }
}

#[cfg(test)]
mod reading_tests {
    use std::sync::Arc;

    use super::SharedText;
    use super::TextInterner;

    /// Draw-command snapshots print commands with `Debug`, so the text must
    /// print as a `String` with the same contents does.
    #[test]
    fn debug_prints_as_a_string_does() {
        let text = "Des Moines \"DM\"";
        assert_eq!(format!("{:?}", Some(SharedText::from(text))), format!("{:?}", Some(text.to_owned())));
    }

    #[test]
    fn an_interned_text_is_held_once() {
        let mut texts = TextInterner::default();
        let first = texts.intern("Shimakaze");
        let second = texts.intern(&String::from("Shimakaze"));
        assert!(Arc::ptr_eq(&first.0, &second.0));
        assert!(!Arc::ptr_eq(&first.0, &texts.intern("Yamato").0));
    }
}
