use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;

use eframe::egui;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

const TRAY_ICON_RGBA: &[u8] = include_bytes!("../assets/tray_icon.rgba");
const TRAY_ICON_SIZE: u32 = 64;

const MENU_SHOW: &str = "cloudpier.show";
const MENU_TOGGLE_LOCAL: &str = "cloudpier.local.toggle";
const MENU_OPEN_PUBLIC: &str = "cloudpier.public.open";
const MENU_EXIT: &str = "cloudpier.exit";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    ShowWindow,
    ToggleWindow,
    ToggleLocalService,
    OpenPublicUrl,
    Exit,
}

enum RawTrayEvent {
    Icon(TrayIconEvent),
    Menu(MenuEvent),
}

pub struct TrayController {
    tray_icon: TrayIcon,
    toggle_local_item: MenuItem,
    events: Receiver<RawTrayEvent>,
    local_running: bool,
}

impl TrayController {
    pub fn new(ctx: &egui::Context, local_running: bool) -> Result<Self, String> {
        let show_item = MenuItem::with_id(MENU_SHOW, "显示 CloudPier", true, None);
        let toggle_local_item = MenuItem::with_id(
            MENU_TOGGLE_LOCAL,
            local_menu_label(local_running),
            true,
            None,
        );
        let open_public_item = MenuItem::with_id(MENU_OPEN_PUBLIC, "打开公网地址", true, None);
        let exit_item = MenuItem::with_id(MENU_EXIT, "退出 CloudPier", true, None);
        let separator_one = PredefinedMenuItem::separator();
        let separator_two = PredefinedMenuItem::separator();

        let menu = Menu::new();
        menu.append_items(&[
            &show_item,
            &separator_one,
            &toggle_local_item,
            &open_public_item,
            &separator_two,
            &exit_item,
        ])
        .map_err(|e| format!("创建托盘菜单失败：{e}"))?;

        let icon = Icon::from_rgba(TRAY_ICON_RGBA.to_vec(), TRAY_ICON_SIZE, TRAY_ICON_SIZE)
            .map_err(|e| format!("加载托盘图标失败：{e}"))?;
        let tray_icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_icon(icon)
            .with_tooltip(tooltip(local_running))
            .with_menu_on_left_click(false)
            .with_menu_on_right_click(true)
            .build()
            .map_err(|e| format!("创建系统托盘图标失败：{e}"))?;

        let (tx, rx) = mpsc::channel();
        let icon_tx = tx.clone();
        let icon_ctx = ctx.clone();
        TrayIconEvent::set_event_handler(Some(move |event| {
            let _ = icon_tx.send(RawTrayEvent::Icon(event));
            icon_ctx.request_repaint();
        }));
        let menu_tx = tx;
        let menu_ctx = ctx.clone();
        MenuEvent::set_event_handler(Some(Arc::new(move |event| {
            let _ = menu_tx.send(RawTrayEvent::Menu(event));
            menu_ctx.request_repaint();
        })));

        Ok(Self {
            tray_icon,
            toggle_local_item,
            events: rx,
            local_running,
        })
    }

    pub fn poll(&self) -> Vec<TrayAction> {
        let mut actions = Vec::new();
        loop {
            match self.events.try_recv() {
                Ok(RawTrayEvent::Menu(event)) => match event.id.as_ref() {
                    MENU_SHOW => actions.push(TrayAction::ShowWindow),
                    MENU_TOGGLE_LOCAL => actions.push(TrayAction::ToggleLocalService),
                    MENU_OPEN_PUBLIC => actions.push(TrayAction::OpenPublicUrl),
                    MENU_EXIT => actions.push(TrayAction::Exit),
                    _ => {}
                },
                Ok(RawTrayEvent::Icon(TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                })) => actions.push(TrayAction::ToggleWindow),
                Ok(_) => {}
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => break,
            }
        }
        actions
    }

    pub fn set_local_running(&mut self, running: bool) {
        if self.local_running == running {
            return;
        }
        self.local_running = running;
        self.toggle_local_item.set_text(local_menu_label(running));
        let _ = self.tray_icon.set_tooltip(Some(tooltip(running)));
    }

    pub fn hide_icon(&self) {
        let _ = self.tray_icon.set_visible(false);
    }
}

impl Drop for TrayController {
    fn drop(&mut self) {
        // TrayIcon's own Drop removes the Windows notification-area icon, but
        // hiding first also handles an app shutdown while Explorer is busy.
        let _ = self.tray_icon.set_visible(false);
    }
}

pub fn local_menu_label(running: bool) -> &'static str {
    if running {
        "停止本地服务"
    } else {
        "启动本地服务"
    }
}

fn tooltip(running: bool) -> String {
    if running {
        "CloudPier 云渡 · 本地服务运行中".to_owned()
    } else {
        "CloudPier 云渡 · 本地服务已停止".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_menu_label_switches_with_state() {
        assert_eq!(local_menu_label(true), "停止本地服务");
        assert_eq!(local_menu_label(false), "启动本地服务");
        assert!(tooltip(true).contains("运行中"));
        assert!(tooltip(false).contains("已停止"));
    }
}
