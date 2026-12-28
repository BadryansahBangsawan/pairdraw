"""Makes the fixtures: a real WebKitGTK opens page.html as tauri://localhost, the origin of Pairdraw.

usage: drive.py <4.1|6.0> <data folder> <kill|close> [bytes of the largest blob]

  older-killed.tar.gz   4.1, kill    one folder per kind, logs never written back
  older-closed.tar.gz   4.1, close
  newer-killed.tar.gz   6.0, kill    one folder per origin, as on macOS from 14

Made with WebKitGTK 2.52.6 (Ubuntu 24.04), each data folder packed whole but for `mediakeys`:

  dbus-run-session -- xvfb-run -a setsid -w python3 drive.py 4.1 $PWD/data kill
  tar --sort=name --owner=0 --group=0 --exclude=mediakeys -C data -cf - . | gzip -9n

`setsid` because `kill` ends every WebKit process of its own process group.
"""
import os, signal, sys, subprocess, gi
api, data, end = sys.argv[1:4]
big = sys.argv[4] if len(sys.argv) > 4 else '6000'
here = os.path.dirname(os.path.abspath(__file__))
html = open(os.path.join(here, 'page.html'), 'rb').read()
if api == '4.1':
    gi.require_version('Gtk', '3.0'); gi.require_version('WebKit2', '4.1')
    from gi.repository import WebKit2 as W, Gtk, GLib, Gio
    manager = W.WebsiteDataManager(base_data_directory=data, base_cache_directory=data + '-cache')
    context = W.WebContext.new_with_website_data_manager(manager)
else:
    gi.require_version('Gtk', '4.0'); gi.require_version('WebKit', '6.0')
    from gi.repository import WebKit as W, Gtk, GLib, Gio
    session = W.NetworkSession.new(data, data + '-cache')
    context = W.WebContext()
def serve(request):
    request.finish(Gio.MemoryInputStream.new_from_bytes(GLib.Bytes.new(html)), len(html), 'text/html')
context.register_uri_scheme('tauri', serve)
context.get_security_manager().register_uri_scheme_as_secure('tauri')
if api == '4.1':
    view = W.WebView.new_with_context(context); Gtk.init([])
    window = Gtk.Window(); window.add(view); window.show_all()
else:
    Gtk.init(); view = W.WebView(web_context=context, network_session=session)
    window = Gtk.Window(); window.set_child(view); window.present()
loop = GLib.MainLoop()
def finish():
    if end == 'kill':
        out = subprocess.run(['pgrep', '-g', str(os.getpgrp()), '-f', 'WebKit(Network|Web)Process'], capture_output=True, text=True).stdout
        for pid in out.split(): os.kill(int(pid), signal.SIGKILL)
        os.kill(os.getpid(), signal.SIGKILL)
    # Time to leave the page, close its databases and write their logs back.
    view.load_uri('about:blank')
    GLib.timeout_add(3000, window.destroy); GLib.timeout_add(6000, loop.quit); return False
def title(*_):
    t = view.get_title() or ''
    if t.startswith(('stored', 'failed')):
        print(t, flush=True)
        GLib.timeout_add(1500, finish)
view.connect('notify::title', title)
view.load_uri('tauri://localhost/?big=' + big)
GLib.timeout_add(60000, lambda: (print('timeout', flush=True), loop.quit()))
loop.run()
