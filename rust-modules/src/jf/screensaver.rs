//! display-misc slice: the titles the backdrop screensaver shows (`screens::screensaver`): what
//! Litefin's `BackdropScreensaver` asks, 50 random films and series of the user's libraries that
//! have a backdrop, with their taglines and logos.
use super::api::{Jf, Q};
use super::models::{BaseItemDto, QueryResult};

impl Jf<'_> {
    /// Up to 50 random films and series with a backdrop; `None` when the server did not answer.
    pub(crate) fn screensaver_titles(&self) -> Option<Vec<BaseItemDto>> {
        let user = self.user_id()?;
        let q = Q::new("/Items").s("userId", &user).s("ImageTypes", "Backdrop").s("EnableImageTypes", "Backdrop,Logo")
            .s("IncludeItemTypes", "Movie,Series").s("SortBy", "Random").b("Recursive", true).s("Fields", "Taglines")
            .i("ImageTypeLimit", 10).i("StartIndex", 0).i("Limit", 50);
        let items = self.get::<QueryResult<BaseItemDto>>(&q.build())?.items;
        items.iter().for_each(super::images::note_logo);
        Some(items)
    }
}
