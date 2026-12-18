//! Observation methods this build adds to `ObservationOps`. The macro puts them
//! inside the trait, so the trait's own file keeps its upstream shape.

macro_rules! more_observation_ops {
    () => {
        /// List relationships only when the adapter can observe them directly.
        fn window_listings(
            &self,
            filter: &WindowFilter,
            deadline: Deadline,
        ) -> Result<Vec<crate::WindowListing>, AdapterError> {
            Ok(self
                .list_windows(filter, deadline)?
                .into_iter()
                .map(crate::WindowListing::from)
                .collect())
        }
        /// Applications installed for the current user, from the system's app
        /// list, whether or not they run now. `launch_app` accepts each one's
        /// name or id.
        fn list_installed_apps(
            &self,
            _deadline: Deadline,
        ) -> Result<Vec<crate::InstalledApp>, AdapterError> {
            Err(AdapterError::not_supported("list_installed_apps"))
        }

        /// The text selected inside the element, read from the platform's own
        /// selection when it reports one. `None` means no selection.
        fn get_selected_text(
            &self,
            _handle: &NativeHandle,
            _deadline: Deadline,
        ) -> Result<Option<String>, AdapterError> {
            Err(AdapterError::not_supported("get_selected_text"))
        }

        /// Recognizer languages installed on this machine, the user's preferred
        /// one first.
        fn recognition_languages(&self, _deadline: Deadline) -> Result<Vec<String>, AdapterError> {
            Err(AdapterError::not_supported("text recognition"))
        }

        /// Reads `png` once per pass, in pass order. Boxes are in `png`'s pixels.
        fn recognize_text(
            &self,
            _png: &[u8],
            _passes: &[crate::OcrPass],
            _deadline: Deadline,
        ) -> Result<Vec<crate::OcrReading>, AdapterError> {
            Err(AdapterError::not_supported("text recognition"))
        }
    };
}

pub(crate) use more_observation_ops;
