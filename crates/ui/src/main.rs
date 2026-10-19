mod agents;
mod app;
mod chats;
mod ds;
mod ipc;
mod onboarding;
mod packs;
mod plans;
mod remove;
mod section;
mod settings;
mod shell;
mod shots;
mod theme;
mod timing;
mod tools;

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(app::App);
}
