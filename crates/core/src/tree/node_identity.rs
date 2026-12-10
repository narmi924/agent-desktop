use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NodeIdentity {
    #[serde(
        rename = "tab_instance",
        skip_deserializing,
        skip_serializing_if = "private_object"
    )]
    pub retained_object: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native_id: Option<crate::ElementIdentifier>,
    /// The name came from another element (a label relation), so it is not
    /// identity when a native id is recorded.
    #[serde(skip)]
    pub name_is_borrowed: bool,
    /// The native id is the element's row position in its sibling list, so it
    /// moves with a sort and is not identity.
    #[serde(skip)]
    pub native_id_is_positional: bool,
}

fn private_object(object: &Option<String>) -> bool {
    !object
        .as_deref()
        .is_some_and(|id| id.starts_with("tab-instance:"))
}
