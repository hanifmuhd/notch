// Hides the Notch window while an app is full screen on its screen. Notch runs through XWayland,
// where it cannot see native Wayland apps go full screen; GNOME Shell sees every window.
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

const isNotch = (w) => w.get_title() === 'Notch' && /claude-notch/i.test(w.get_wm_class() ?? '');

export default class NotchFullscreen extends Extension {
    enable() {
        this._ids = [
            global.display.connect('in-fullscreen-changed', () => this._sync()),
            global.display.connect('window-created', () => this._sync()),
        ];
        this._sync();
    }

    disable() {
        this._ids.forEach((id) => global.display.disconnect(id));
        this._ids = null;
        this._each((actor) => actor.show());
    }

    _each(fn) {
        for (const actor of global.get_window_actors()) {
            if (isNotch(actor.meta_window)) fn(actor, actor.meta_window);
        }
    }

    _sync() {
        this._each((actor, w) => {
            if (global.display.get_monitor_in_fullscreen(w.get_monitor())) actor.hide();
            else actor.show();
        });
    }
}
