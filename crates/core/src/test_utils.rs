#[macro_export]
macro_rules! assert_serde_json_roundtrip {
    ($json:expr, $expected:expr $(,)?) => {{
        #[track_caller]
        fn check<'de, T>(json: &'de str, expected: &T)
        where
            T: ::serde::Serialize
                + ::serde::Deserialize<'de>
                + ::std::cmp::PartialEq
                + ::std::fmt::Debug,
        {
            // string -> object
            let actual: T = match ::serde_json::from_str(json) {
                Ok(v) => v,
                Err(e) => panic!("deserialization failed: {e}\njson: {json}"),
            };
            assert_eq!(&actual, expected, "deserialized object differs");

            // object -> string, compared as Value to ignore whitespace and key order
            let want: ::serde_json::Value = match ::serde_json::from_str(json) {
                Ok(v) => v,
                Err(e) => panic!("invalid JSON: {e}\njson: {json}"),
            };
            let got = match ::serde_json::to_value(expected) {
                Ok(v) => v,
                Err(e) => panic!("serialization failed: {e}"),
            };
            assert_eq!(got, want, "serialized JSON differs");
        }

        check(::std::convert::AsRef::<str>::as_ref(&$json), &$expected);
    }};
}