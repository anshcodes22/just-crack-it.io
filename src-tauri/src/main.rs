#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
            // SAFETY: Called once at process startup before spawning any worker threads.
            unsafe {
                std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
            }
        }
        if std::env::var_os("GDK_BACKEND").is_none()
            && std::env::var_os("DISPLAY").is_some_and(|v| !v.is_empty())
        {
            // SAFETY: Called once at process startup before spawning any worker threads;
            // X11/XWayland enables explicit window placement below the toolbar and X11 global hotkeys.
            unsafe {
                std::env::set_var("GDK_BACKEND", "x11");
            }
        }
    }

    crackit_lib::run();
}
