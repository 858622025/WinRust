//! Start menu card on Personalization. The switches read the shared per-user preferences live; topbar is notified
//! after each write so an open Start menu updates immediately.

use super::*;
use winrust_common::startmenu::{self, StartLayout};

pub(super) fn list_on() -> Option<bool> { Some(startmenu::load().layout == StartLayout::List) }

/// Grouping only affects the list layout. In grid mode the switch is shown disabled while its saved choice is kept.
pub(super) fn group_on() -> Option<bool> {
    let p = startmenu::load();
    (p.layout == StartLayout::List).then_some(p.group_by_initial)
}

pub(super) fn rows() -> Vec<Row> {
    vec![
        Row::Header(t!("Меню «Пуск»", "Start menu", ja: "スタート メニュー", pt: "Menu Iniciar", zh: "开始菜单", es: "Menú Inicio", de: "Startmenü", fr: "Menu Démarrer", tr: "Başlat menüsü", tw: "開始功能表", ko: "시작 메뉴").into()),
        Row::Switch(t!("Показывать все приложения списком", "Show all apps as a list", ja: "すべてのアプリを一覧で表示", pt: "Mostrar todos os apps como lista", zh: "全部应用以列表显示", es: "Mostrar todas las aplicaciones como lista", de: "Alle Apps als Liste anzeigen", fr: "Afficher toutes les applications en liste", tr: "Tüm uygulamaları liste olarak göster", tw: "全部應用程式以清單顯示", ko: "모든 앱을 목록으로 표시").into(), list_on, Op::StartList),
        Row::Switch(t!("Группировать по первой букве названия", "Group by the first letter of the name", ja: "名前の先頭の文字でグループ化", pt: "Agrupar pela primeira letra do nome", zh: "按名称首字母分组", es: "Agrupar por la primera letra del nombre", de: "Nach dem ersten Buchstaben des Namens gruppieren", fr: "Grouper par première lettre du nom", tr: "Adın ilk harfine göre grupla", tw: "依名稱首字母分組", ko: "이름 첫 글자로 그룹화").into(), group_on, Op::StartGroups),
    ]
}

pub(super) fn toggle(op: Op, hwnd: HWND) {
    let mut p = startmenu::load();
    match op {
        Op::StartList => p.toggle_list(),
        // A disabled switch in grid mode must not silently change the value saved for the next list view.
        Op::StartGroups if p.layout == StartLayout::List => p.toggle_group(),
        Op::StartGroups => return,
        _ => return,
    }
    let saved = startmenu::save(p);
    if saved {
        startmenu::broadcast();
        // Our own displayed switches are read live from the file.
        unsafe { InvalidateRect(hwnd, std::ptr::null(), 0) };
    } else {
        crate::note(t!("Не удалось сохранить настройки меню «Пуск».", "Could not save the Start menu settings.", zh: "无法保存开始菜单设置。", tw: "無法儲存開始功能表設定。").to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switch_value_types_match_the_shared_preference_fields() {
        let p = winrust_common::startmenu::StartPrefs::default();
        assert!(p.group_by_initial);
        assert_eq!(p.layout, StartLayout::List);
    }
}
