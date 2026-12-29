//! shared — things three or more objects use (app side). Anything other apps
//! could use belongs in `sp`, not here.

use crate::user::User;

/// Where the whole app is in the sign-in lifecycle. The root component swaps
/// screens on this; login and sign-out write to it.
#[derive(Clone)]
pub enum AuthState {
    /// The initial "who am I?" request is still in flight.
    Loading,
    /// Not signed in — show the login screen.
    Out,
    /// Signed in as this user — show the app shell.
    In(User),
}
