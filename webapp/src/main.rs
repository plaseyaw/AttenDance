use leptos::prelude::*;
use leptos::task::spawn_local;

mod api;

#[component]
fn App() -> impl IntoView {
    let (msg, set_msg) = signal(String::new());

    let try_login = move |_| {
        spawn_local(async move {
            match api::login("peamangga@gmail.com", "voidaltar").await {
                Ok(res) => {
                    api::save_token(&res.token);
                    set_msg.set(format!("logged in as {} ({})", res.name, res.role))
                }
                Err(e) => set_msg.set(format!("error: {e}")),
            }
        });
    };
   
    view! {
    <h1> "AttenDance" </h1>
    <button on:click= try_login>"Test Login"</button>
    <p>{move ||msg.get()}</p>
    }
}



fn main() {
    console_error_panic_hook::set_once();
    mount_to_body(App);
}
