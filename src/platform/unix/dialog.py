"""Plain text confirmations and paths with unambiguous JSON framing."""
import json
import sys
import gi
gi.require_version("Gtk", "3.0")
from gi.repository import Gtk

request = json.load(sys.stdin.buffer)
if "choices" in request:
    dialog = Gtk.Dialog(title=request["title"])
    dialog.add_button(request["cancel"], Gtk.ResponseType.CANCEL)
    dialog.add_button(request["ok"], Gtk.ResponseType.OK)
    choices = Gtk.ComboBoxText(margin=16)
    for value in request["choices"]:
        choices.append_text(value)
    choices.set_active(0)
    dialog.get_content_area().pack_start(choices, True, True, 0)
    dialog.set_default_size(380, 110)
    dialog.show_all()
    result = choices.get_active() if dialog.run() == Gtk.ResponseType.OK else None
elif "message" in request:
    dialog = Gtk.Dialog(title=request["title"])
    dialog.add_button(request["cancel"], Gtk.ResponseType.CANCEL)
    dialog.add_button(request["action"], Gtk.ResponseType.OK)
    dialog.set_default_response(Gtk.ResponseType.CANCEL)
    dialog.set_default_size(460, 245)
    scroll = Gtk.ScrolledWindow()
    body = Gtk.TextView(editable=False, wrap_mode=Gtk.WrapMode.WORD_CHAR, margin=14)
    body.get_buffer().set_text(request["message"])
    scroll.add(body)
    dialog.get_content_area().pack_start(scroll, True, True, 0)
    dialog.show_all()
    result = dialog.run() == Gtk.ResponseType.OK
else:
    save = request["save"]
    action = Gtk.FileChooserAction.SAVE if save else Gtk.FileChooserAction.OPEN
    if request.get("folder"):
        action = Gtk.FileChooserAction.SELECT_FOLDER
    dialog = Gtk.FileChooserNative.new(request["title"], None, action, None, None)
    dialog.set_local_only(True)
    if save:
        dialog.set_current_name(save)
    else:
        dialog.set_select_multiple(request["many"])
    result = dialog.get_filenames() if dialog.run() == Gtk.ResponseType.ACCEPT else []
print(json.dumps(result))
dialog.destroy()
