from win_helpers import *
from tempfile import TemporaryDirectory
import os
from PIL import Image


def view_test_window(app, name):
    gdi = c.WinDLL("gdi32")
    rect = w.RECT()
    assert get_rect(app, c.byref(rect))
    width, height = rect.right-rect.left, rect.bottom-rect.top
    get_dc = api(user,"GetWindowDC",w.HDC,w.HWND)
    dc = get_dc(app)
    mem = api(gdi,"CreateCompatibleDC",w.HDC,w.HDC)(dc)
    bitmap = api(gdi,"CreateCompatibleBitmap",w.HBITMAP,w.HDC,c.c_int,c.c_int)(dc,width,height)
    select = api(gdi,"SelectObject",w.HANDLE,w.HDC,w.HANDLE)
    previous = select(mem, bitmap)
    assert api(user,"PrintWindow",w.BOOL,w.HWND,w.HDC,w.UINT)(app,mem,2)
    select(mem,previous)
    buf = c.create_string_buffer(4*width*height)
    header = (c.c_int*10)(40,width,-height,0x00200001,0,0,0,0,0,0)
    assert api(gdi,"GetDIBits",c.c_int,w.HDC,w.HBITMAP,w.UINT,w.UINT,c.c_void_p,c.c_void_p,w.UINT)(mem,bitmap,0,height,buf,header,0)
    Image.frombytes("RGB",(width,height),buf.raw,"raw","BGRX").save(root / name)
    api(gdi,"DeleteObject",w.BOOL,w.HANDLE)(bitmap)
    api(gdi,"DeleteDC",w.BOOL,w.HDC)(mem)
    api(user,"ReleaseDC",c.c_int,w.HWND,w.HDC)(app,dc)


def exercise(executable, folder):
    first = folder / 'Uno á.txt'
    second = folder / 'Dos 🦀.txt'
    first.write_bytes(b'Uno\n')
    second.write_bytes(b'Dos\n')
    environment = {**os.environ, 'LOCALAPPDATA': str(folder / 'perfil')}
    env = c.create_unicode_buffer('\0'.join(f'{key}={value}' for key, value in sorted(environment.items(), key=lambda pair: pair[0].upper())) + '\0\0')
    profile = folder / 'perfil' / 'Blog-Rust'
    desktop_name = f'BlogRustDiseno{thread_id()}'
    old_desktop = thread_desktop(thread_id())
    desktop = create_desktop(desktop_name, None, None, 0, 0x01FF, None)
    if not desktop or not set_desktop(desktop):
        raise c.WinError(c.get_last_error())
    processes = []

    def start(*paths):
        startup = Startup(cb=c.sizeof(Startup), desktop=desktop_name)
        process = Process()
        command = c.create_unicode_buffer(subprocess.list2cmdline([str(executable), *map(str, paths)]))
        if not create_process(str(executable), command, None, None, False, 0x400, c.addressof(env), None, c.byref(startup), c.byref(process)):
            raise c.WinError(c.get_last_error())
        processes.append(process)
        return process

    def window(process):
        return until(lambda: app_window(process.id, 'BlogRustTabbedEditor'), 'editor window')

    def title(process, name):
        return app_window(process.id, '#32770', name)

    def child(app, id):
        return until(lambda: get_item(app, id), f'control {id}')

    def command(app, id, notification=0):
        assert post(app, 0x0111, id | (notification << 16), get_item(app,id) or 0)

    def click(hwnd, x, y):
        assert post(hwnd, 0x0201, 1, x | (y << 16))
        assert post(hwnd, 0x0202, 0, x | (y << 16))

    def editor(app):
        return until(lambda: next((hwnd for hwnd in windows(app) if kind(hwnd).upper() == 'RICHEDIT50W' and visible(hwnd)), None), 'visible editor')

    def replace(hwnd, value):
        deliver(hwnd, 0x00B1, 0, -1)
        buf = c.create_unicode_buffer(value)
        deliver(hwnd, 0x00C2, 1, c.addressof(buf))

    def dimensions(hwnd):
        rect = w.RECT()
        assert get_rect(hwnd, c.byref(rect))
        return rect

    def press_command(app, identifier):
        deliver(app, 0x0111, identifier, get_item(app, identifier) or 0)

    def entry(app, identifier, value):
        buffer = c.create_unicode_buffer(value)
        deliver(child(app, identifier), 0x000C, 0, c.addressof(buffer))

    def drag(tabs, start, finish):
        deliver(tabs, 0x0201, 1, start | (14 << 16))
        deliver(tabs, 0x0200, 1, finish | (14 << 16))
        deliver(tabs, 0x0202, 0, finish | (14 << 16))

    def select_tab(tabs, index):
        count=deliver(tabs,0x1304)
        width=min(152,(dimensions(tabs).right-dimensions(tabs).left-6)//count)
        click(tabs, 30 + width * index, 14)
        until(lambda: deliver(tabs,0x130B) == index, f'select tab {index}')

    try:
        process = start(first, second)
        app = window(process)
        tabs = child(app, 106)
        until(lambda: deliver(tabs, 0x1304) == 2 and second.name in text(app), 'two startup tabs')
        assert text(editor(app)) == 'Dos\r\n'
        status = child(app, 135)
        for identifier, caption in [(107,"Archivo"),(116,"Editar"),(108,"Formato")]:
            button = child(app, identifier)
            assert visible(button) and text(button) == caption
            assert dimensions(button).top >= dimensions(tabs).bottom
        assert dimensions(tabs).top < dimensions(editor(app)).top
        assert visible(status)

        until(lambda: '4 caracteres' in text(status), 'character count')
        def choose_list(hwnd,proc,identifier,position):
            if identifier:command(hwnd,identifier)
            popup=until(lambda: app_window(proc.id,'#32768'),'list menu')
            time.sleep(.08)
            handle=deliver(popup,0x1e1)
            def item_name(number):
                label=c.create_unicode_buffer(500)
                api(user,"GetMenuStringW",c.c_int,w.HANDLE,w.UINT,w.LPWSTR,c.c_int,w.UINT)(handle,number,label,len(label),0x400)
                return label.value
            print('Menu',identifier,item_name(0),item_name(1))
            assert post(popup,0x1e5,position,0)
            time.sleep(.04)
            assert post(popup,0x0100,0x0d,1)
            assert post(popup,0x0102,0x0d,1)
            until(lambda: not visible(popup),'list menu selection',2)
        assert visible(child(app,302))
        xy=dimensions(app)
        assert deliver(app,0x84,0,((xy.top+17)<<16)|((xy.left+19)&65535))==1
        view_test_window(app, 'clasico.png')
        assert '✓ Guardado' in text(status) and '1 palabra' in text(status), text(status)
        deliver(editor(app), 0x020A, (120 << 16) | 8, 0)
        until(lambda: '110%' in text(status), 'Ctrl+wheel zoom')
        press_command(app,138)
        until(lambda: '100%' in text(status), 'normal zoom')

        deliver(child(app, 150), 0xf5)
        until(lambda: deliver(tabs, 0x1304) == 3, 'new tab via +')
        assert 'Sin título' in text(app)
        click(tabs, 445, 14)
        until(lambda: deliver(tabs, 0x1304) == 2, 'close tab via its x')

        src=folder/'demo.rs'
        src.write_text('fn main() {\n    // Saludo en Rust\n    let mensaje = "Hola, mundo";\n    for i in 1..4 {\n        println!("{i} {mensaje}");\n    }\n}\n',encoding='utf8')
        testproc=start(src)
        assert wait(testproc.handle,7000)==0
        until(lambda:'Rust' in text(status) and visible(child(app,160)),'Rust mode')
        view_test_window(app,'codigo.png')
        press_command(app,166)
        entry(app,140,'4')
        press_command(app,124)
        until(lambda:'Ln 4, Col 1' in text(status),'go to line')
        press_command(app,105)
        press_command(app,173)
        until(lambda:'Rust' in text(status) and visible(child(app,160)),'reopen code')
        press_command(app,105)
        py=folder/'sample.py'
        py.write_text('def suma(a, b):\n    return a + b\n',encoding='utf8')
        assert wait(start(py).handle,7000)==0
        until(lambda:'Python' in text(status),'python auto')
        deliver(editor(app),0xb1,0,0)
        deliver(editor(app),0x102,ord('('),1)
        assert text(editor(app)).startswith('()def')
        deliver(editor(app),0x102,13,1)
        assert text(editor(app)).startswith('(\r\n    \r\n)'),repr(text(editor(app)))
        press_command(app,103)
        press_command(app,105)
        command(app, 165)
        font = child(app, 111)
        until(lambda: visible(font), 'format toolbar expanded')
        assert dimensions(font).top > dimensions(tabs).top
        view_test_window(app,'claro.png')
        press_command(app,101)
        sample='palabra ' * 100
        replace(editor(app),sample)
        assert deliver(editor(app),0x00BA) > 1, 'wrap on did not wrap text'
        press_command(app,119)
        assert '✓' not in text(child(app,119))
        assert deliver(editor(app),0x00BA) == 1, 'wrap off did not produce one line'
        press_command(app,119)
        assert '✓' in text(child(app,119))
        assert deliver(editor(app),0x00BA) > 1, 'wrap did not turn back on'
        assert text(editor(app)) == sample
        command(app,105)
        discard = until(lambda: title(process,'Blog-Rust'), 'wrap test discard prompt')
        assert post(discard,0x0111,7,get_item(discard,7) or 0)
        until(lambda: deliver(tabs,0x1304)==2 and second.name in text(app), 'discarded scratch')
        deliver(font, 0x014E, 1)
        command(app, 111, 1)
        preferences = profile / 'apariencia.txt'
        until(lambda: preferences.exists() and 'Segoe UI' in preferences.read_text(encoding='utf-8'), 'font choice saved')
        command(app, 165)
        until(lambda: not visible(font), 'format toolbar folded')

        command(app, 109)
        theme = child(app, 110)
        until(lambda: visible(theme), 'settings show theme switch')
        command(app, 110)
        until(lambda: preferences.read_text(encoding='utf-8').startswith('oscuro'), 'dark theme saved')
        assert '─●' in text(theme)
        view_test_window(app,'ajustes.png')
        press_command(app,109)
        assert not text(app).startswith('*')
        resize=api(user, 'MoveWindow', w.BOOL,w.HWND,c.c_int,c.c_int,c.c_int,c.c_int,c.c_int)
        assert resize(app,10,10,484,365,1)
        press_command(app,165)
        assert dimensions(child(app,119)).right <= dimensions(app).right
        time.sleep(.17)
        view_test_window(app,'compacto.png')
        press_command(app,165)
        for _ in range(6):
            press_command(app,101)
        assert deliver(tabs,0x1304)==8
        view_test_window(app,'muchas.png')
        for _ in range(6):
            press_command(app,105)
        assert deliver(tabs,0x1304)==2
        assert second.name in text(app)
        assert resize(app,10,10,820,600,1)
        assert wait(start(src).handle,7000)==0
        until(lambda:'Rust' in text(status) and visible(child(app,160)),'dark Rust')
        view_test_window(app,'codigo-oscuro.png')
        original=text(editor(app))
        assert not visible(child(app,302))
        choose_list(app,process,160,0)
        until(lambda: visible(child(app,302)) and not visible(child(app,160)), 'return to normal')
        assert text(editor(app))==original
        deliver(editor(app),0xb1,0,2)
        press_command(app,302)
        assert text(editor(app))==original
        view_test_window(app,'negrita.png')
        press_command(app,303)
        assert text(editor(app))==original
        press_command(app,307)
        assert text(editor(app))==original
        choose_list(app,process,164,0)
        until(lambda:visible(child(app,160)), 'automatic code')
        choose_list(app,process,174,0)
        until(lambda:visible(child(app,302)), 'selector to normal')
        choose_list(app,process,164,0)
        until(lambda:visible(child(app,160)), 'automatic again')
        press_command(app,166)
        entry(app,140,'4')
        press_command(app,124)
        until(lambda:'Ln 4, Col 1' in text(status),'recover line after mode change')
        print('Passed logo, both exit routes, bold, remove formatting, auto-detection.')
        assert 'Ln 4, Col 1' in text(status)
        deliver(editor(app),0xb1,0,0)
        press_command(app,175)
        assert text(editor(app)).startswith('// fn')
        press_command(app,175)
        assert text(editor(app)).startswith('fn')
        press_command(app,176)
        assert text(editor(app)).startswith('fn main() {\r\nfn main() {')
        press_command(app,167)
        entry(app,140,'main')
        until(lambda:'2 resultados' in text(child(app,144)),'count across documents')
        press_command(app,179)
        entry(app,140,'MAIN')
        until(lambda:'0 resultados' in text(child(app,144)),'case options')
        press_command(app,179)
        entry(app,140,'Dos')
        press_command(app,124)
        until(lambda:second.name in text(app),'jump to other tab')
        press_command(app,128)
        select_tab(tabs,2)
        src.write_text('external update',encoding='utf8')
        command(app,103)
        warning=until(lambda:title(process,'Blog-Rust'),'external warning')
        assert post(warning,0x111,7,get_item(warning,7) or 0)
        until(lambda:not visible(warning),'external warning closed')
        assert src.read_text(encoding='utf8')=='external update'
        command(app,105)
        discard=until(lambda:title(process,'Blog-Rust'),'discard test rust')
        assert post(discard,0x111,7,get_item(discard,7) or 0)
        until(lambda:deliver(tabs,0x1304)==2,'closed test rust')
        print('Passed code editing, cross-file search and external change check.')
        press_command(app,101)
        replace(editor(app),'\r\n'.join(f'Línea {i} de prueba' for i in range(1,101)))
        deliver(editor(app),0xb1,0,0)
        deliver(editor(app),0xb7)
        deliver(editor(app),0x115,6)
        until(lambda:'400 palabras' in text(status) and 'Sin guardar' in text(status),'words and unsaved')
        bar=child(app,153)
        info=(c.c_int*7)(28,7,0,0,0,0,0)
        getscroll=api(user,'GetScrollInfo',w.BOOL,w.HWND,c.c_int,c.c_void_p)
        print('scrollinfo',getscroll(editor(app),1,c.byref(info)),list(info),hex(user.GetWindowLongW(editor(app),-16)),visible(bar),dimensions(bar).bottom-dimensions(bar).top)
        view_test_window(app,'barra.png')
        print('Status',text(status),dimensions(bar).right-dimensions(bar).left)
        deliver(bar,0x201,1,(10<<16)|8)
        deliver(bar,0x200,1,(218<<16)|8)
        deliver(bar,0x202,0,(218<<16)|8)
        time.sleep(.1)
        view_test_window(app,'deslizado.png')
        line=deliver(editor(app),0xce)
        print('Scrolled',line)
        assert line>10
        deliver(bar,0x201,1,(218<<16)|8)
        deliver(bar,0x200,1,(460<<16)|8)
        deliver(bar,0x202,0,(460<<16)|8)
        end_line=deliver(editor(app),0xce)
        print('end',end_line)
        if end_line>line:
            line=end_line
        deliver(bar,0x20A,(120<<16),0)
        until(lambda:deliver(editor(app),0xce)<line,'wheel on bar',2)
        command(app,105)
        discard=until(lambda:title(process,'Blog-Rust'),'scroll test close')
        assert post(discard,0x111,7,get_item(discard,7) or 0)
        until(lambda:deliver(tabs,0x1304)==2,'close scroll tab')
        print('After theme:',text(app),text(child(app,135)), [path.name for path in (profile / 'Borradores').glob('*.draft')])

        forwarded = start(first)
        assert wait(forwarded.handle, 7000) == 0
        assert sum(kind(hwnd) == 'BlogRustTabbedEditor' for hwnd in windows()) == 1
        until(lambda: first.name in text(app), 'open through one-window forwarding')
        assert deliver(tabs, 0x1304) == 2
        extras = [folder / f'Nota {number}.txt' for number in range(3, 7)]
        for path in extras:
            path.write_text(path.stem, encoding='utf8')
        launched = [start(path) for path in extras[:2]]
        for runner in launched:
            assert wait(runner.handle, 7000) == 0
        until(lambda: deliver(tabs, 0x1304) == 4, 'separate launches opened two additional tabs')
        command(app, 102)
        dialog = until(lambda: title(process, 'Abrir archivos'), 'Open dialog')
        field = until(lambda: next((hwnd for hwnd in windows(dialog)
                                    if kind(hwnd) == 'Edit' and kind(parent_of(hwnd)) == 'ComboBox'
                                    and visible(hwnd)), None), 'Open file field')
        names = c.create_unicode_buffer(' '.join(f'"{path}"' for path in extras[2:]))
        deliver(field, 0x000C, 0, c.addressof(names))
        assert post(get_item(dialog, 1), 0x00F5, 0, 0)
        until(lambda: deliver(tabs, 0x1304) == 6, 'two files opened from dialog selection')
        assert sum(kind(hwnd) == 'BlogRustTabbedEditor' for hwnd in windows()) == 1
        select_tab(tabs, 1)
        press_command(app, 130)
        assert deliver(tabs, 0x1304) == 2
        select_tab(tabs, 0)
        print('Passed: separate launches and multi-select Open use one window.')

        drag(tabs,40,190)
        until(lambda: deliver(tabs,0x130B) == 1 and first.name in text(app), 'first dragged to second position')
        select_tab(tabs,0)
        assert second.name in text(app)
        press_command(app,101)
        press_command(app,101)
        assert deliver(tabs,0x1304) == 4
        select_tab(tabs,1)
        press_command(app,130)
        assert deliver(tabs,0x1304) == 2 and first.name in text(app)
        press_command(app,129)
        assert deliver(tabs,0x1304) == 1 and first.name in text(app)
        readd = start(second)
        assert wait(readd.handle, 7000) == 0
        until(lambda: second.name in text(app) and deliver(tabs,0x1304)==2, 'secondary readded')
        replace(editor(app),'dos cambios')
        select_tab(tabs,0)
        replace(editor(app),'uno 🦀\r\nUno y uno')
        until(lambda: 'Ln 2, Col 10' in text(status), 'CRLF and emoji-aware cursor position')
        press_command(app,123)
        assert visible(child(app,140)) and visible(child(app,141))
        entry(app,140,'uno')
        entry(app,141,'Azul')
        until(lambda:'3 resultados' in text(child(app,144)),'three hits in active file')
        view_test_window(app,'oscuro.png')
        press_command(app,124)
        press_command(app,126)
        assert text(editor(app)) == 'Azul 🦀\r\nUno y uno', text(editor(app))
        press_command(app,127)
        assert text(editor(app)) == 'Azul 🦀\r\nAzul y Azul', text(editor(app))
        press_command(app,117)
        assert text(editor(app)) == 'Azul 🦀\r\nUno y uno', text(editor(app))
        press_command(app,118)
        assert text(editor(app)) == 'Azul 🦀\r\nAzul y Azul', text(editor(app))
        press_command(app,128)
        assert post(tabs,0x0205,0,(14<<16)|35)
        menu = until(lambda: app_window(process.id,'#32768'),'right click menu')
        assert post(app,0x001F,0,0)
        until(lambda: not visible(menu),'context menu closed')
        press_command(app,115)
        assert first.read_bytes() == 'Azul 🦀\nAzul y Azul'.encode(),first.read_bytes()
        assert second.read_bytes() == b'dos cambios'
        assert not text(app).startswith('*')
        until(lambda:'✓ Guardado' in text(status),'status after saving')
        print('Passed: zoom, status, wrap, tab dragging, group closes, search, replace, undo, redo, multi-file save.')

        command(app, 113)
        printer_dialog = until(lambda: next((hwnd for hwnd in windows() if owner(hwnd) == process.id and kind(hwnd) == '#32770'), None), 'printing dialog')
        print('Printing dialog title:', text(printer_dialog))
        assert 'imprim' in text(printer_dialog).lower() or 'print' in text(printer_dialog).lower()
        assert post(printer_dialog, 0x0010, 0, 0)
        until(lambda: not visible(printer_dialog), 'printing dialog cancelled')

        replace(editor(app), 'Texto recuperado 🦀')
        until(lambda: any('Texto recuperado'.encode() in f.read_bytes() for f in (profile / 'Borradores').glob('*.draft')), 'periodic recovery file')
        print('Before unexpected close:',text(app),text(child(app,135)), [path.name for path in (profile / 'Borradores').glob('*.draft')])
        assert first.read_bytes() == 'Azul 🦀\nAzul y Azul'.encode()
        assert terminate(process.handle, 1)
        assert wait(process.handle, 5000) == 0

        reopened = start()
        restored = window(reopened)
        dialog = until(lambda: title(reopened, 'Blog-Rust'), 'recovery prompt after forced exit')
        assert post(dialog, 0x0111, 6, get_item(dialog, 6) or 0)
        time.sleep(.5)
        print('Restored:',text(restored),text(editor(restored)),deliver(child(restored,106),0x1304), [path.name for path in (profile / 'Borradores').glob('*.draft')])
        until(lambda: first.name in text(restored) and text(editor(restored)) == 'Texto recuperado 🦀', 'draft restored')
        assert deliver(child(restored,106),0x1304)==2 and deliver(child(restored,106),0x130B)==0
        assert text(restored).startswith('* ')
        assert '─●' in text(child(restored, 110))
        command(restored, 103)
        prompt=until(lambda:title(reopened,'Blog-Rust'),'save recovered warning')
        assert post(prompt,0x111,6,get_item(prompt,6) or 0)
        until(lambda: first.read_text(encoding='utf-8') == 'Texto recuperado 🦀', 'recovered text saved explicitly')
        assert not list((profile / 'Borradores').glob('*.draft'))
        press_command(restored,101)
        replace(editor(restored),'nota pendiente')
        command(restored,129)
        time.sleep(.12)
        assert deliver(child(restored,106),0x1304)==1
        select_current = child(restored,106)
        press_command(restored,101)
        select_tab(select_current,0)
        command(restored,130)
        until(lambda: deliver(select_current,0x1304)==1, 'close tabs to the right')
        press_command(restored,101)
        command(restored,129)
        cancel = until(lambda: title(reopened, 'Blog-Rust'), 'group discard prompt')
        assert post(cancel,0x0111,2,get_item(cancel,2) or 0)
        until(lambda: not visible(cancel), 'cancelled group close')
        assert deliver(select_current,0x1304)==2
        assert text(editor(restored)) == 'nota pendiente'
        command(restored,103)
        choose_file(reopened.id, 'Guardar como',folder / 'recuperada.txt')
        until(lambda: (folder/'recuperada.txt').exists(),'save as after cancellation')
        assert (folder/'recuperada.txt').read_bytes() == 'nota pendiente'.encode()
        def cursor(hwnd):
            return deliver(hwnd,0x00B0)&65535
        def close_app(hwnd,proc):
            assert post(hwnd, 0x0010, 0, 0)
            assert wait(proc.handle, 7000) == 0
        def tab_option(hwnd,proc,offset,option):
            assert post(child(hwnd,106),0x0205,0,(14<<16)|offset)
            choose_list(hwnd,proc,0,option)
        tab_option(restored,reopened,180,0)
        assert '•' in text(restored)
        select_tab(select_current,1)
        press_command(restored,129)
        assert deliver(select_current,0x1304)==2
        tab_option(restored,reopened,28,0)
        assert '•' not in text(restored)
        select_tab(select_current,1)
        press_command(restored,129)
        assert deliver(select_current,0x1304)==1
        tab_option(restored,reopened,28,1)
        until(lambda:deliver(select_current,0x1304)==2,'duplicated tab')
        assert text(editor(restored))=='nota pendiente'
        command(restored,105)
        discard=until(lambda:title(reopened,'Blog-Rust'),'discard copy')
        assert post(discard,0x111,7,get_item(discard,7) or 0)
        until(lambda:deliver(select_current,0x1304)==1,'closed duplicate')
        print('Passed pinning, protected group closure and duplication.')
        assert resize(restored,65,52,735,474,1)
        geometry=dimensions(restored)
        deliver(editor(restored),0xb1,4,4)
        press_command(restored,101)
        replace(editor(restored),'versión 1 🦀')
        deliver(restored,0x0113,1,0)
        replace(editor(restored),'versión 2 🦀')
        deliver(editor(restored),0xb1,3,3)
        close_app(restored,reopened)
        assert (profile/'pestanas.bin').exists()
        assert len(list((profile/'Historial').glob('*.version')))>=2
        resumed=start()
        main=window(resumed)
        strip=child(main,106)
        time.sleep(.15)
        print('Resumed',deliver(strip,0x1304),text(main),text(editor(main)),cursor(editor(main)))
        until(lambda: deliver(strip,0x1304)==2 and 'versión 2' in text(editor(main)), 'automatic session')
        assert deliver(strip,0x130b)==1
        assert cursor(editor(main))==3,cursor(editor(main))
        final_rect=dimensions(main)
        assert bytes(geometry)==bytes(final_rect), (bytes(geometry),bytes(final_rect))
        select_tab(strip,0)
        assert cursor(editor(main))==4
        press_command(main,105)
        assert deliver(strip,0x1304)==1
        choose_list(main,resumed,151,0)
        time.sleep(.2)
        print('Recent opened',text(main),deliver(strip,0x1304),[text(wnd) for wnd in windows() if owner(wnd)==resumed.id])
        until(lambda: deliver(strip,0x1304)==2 and 'recuperada.txt' in text(main),'recent file',2)
        assert cursor(editor(main))==4
        choose_list(main,resumed,152,0)
        choose_list(main,resumed,0,0)
        until(lambda: deliver(strip,0x1304)==3,'history version opened',2)
        assert text(editor(main))=='versión 1 🦀',text(editor(main))
        assert text(main).startswith('* ')
        select_tab(strip,0)
        assert text(editor(main))=='versión 2 🦀'
        print('Passed: saved and unsaved tabs, cursor across session and recent files, geometry, isolated history restore.')
        import struct
        def drop_files(target,paths):
            names=('\0'.join(map(str,paths))+'\0\0').encode('utf-16-le')
            data=struct.pack('<IiiII',20,10,10,0,1)+names
            alloc=api(kernel,'GlobalAlloc',w.HANDLE,w.UINT,c.c_size_t)
            lock=api(kernel,'GlobalLock',c.c_void_p,w.HANDLE)
            unlock=api(kernel,'GlobalUnlock',w.BOOL,w.HANDLE)
            hdrop=alloc(0x42,len(data))
            assert hdrop
            ptr=lock(hdrop)
            assert ptr
            c.memmove(ptr,data,len(data))
            unlock(hdrop)
            assert post(target,0x0233,hdrop,0)
        assert api(user,"GetWindowLongW",c.c_long,w.HWND,c.c_int)(editor(main),-20)&16
        drop_files(editor(main),[first,second,first])
        until(lambda: deliver(strip,0x1304)==5 and first.name in text(main),'drop to editor with duplicate',2)
        print('Passed: WM_DROPFILES with two distinct files and a duplicate.')
        deliver(main,0x112,0xf030)
        close_app(main,resumed)
        maximized=start()
        large=window(maximized)
        until(lambda: api(user,'IsZoomed',w.BOOL,w.HWND)(large),'maximized geometry',2)
        until(lambda: deliver(child(large,106),0x1304)==5,'all five restored',2)
        press_command(large,101)
        for i in range(34):
            replace(editor(large),f'cambio {i}')
            deliver(large,0x0113,1,0)
        versions=sorted((profile/'Historial').glob('*.version'))
        assert sum(b'cambio ' in p.read_bytes() for p in versions)==1
        close_app(large,maximized)
        fresh=folder/'perfil anterior'
        prior=fresh/'Blog-Rust'
        prior.mkdir(parents=True)
        manifest=b'BlogRustTabs1\n'+bytes(4)+(str(first)+'\0\0').encode('utf-16-le')
        (prior/'pestanas.bin').write_bytes(manifest)
        environment['LOCALAPPDATA']=str(fresh)
        env=c.create_unicode_buffer('\0'.join(f'{key}={value}' for key,value in sorted(environment.items(),key=lambda pair:pair[0].upper()))+'\0\0')
        old=start()
        legacy=window(old)
        prompt=until(lambda:title(old,'Blog-Rust'),'old recovery prompt')
        assert post(prompt,0x0111,6,get_item(prompt,6) or 0)
        until(lambda: first.name in text(legacy),'old session loaded')
        close_app(legacy,old)
        assert (prior/'pestanas.bin').read_bytes().startswith(b'BlogRustTabs3\n\x01')
        print('Passed: maximized launch, history throttling and migration of legacy session.')
        print('Passed: compact layout, plus, tab close, format strip, saved font and theme, printing dialog, single-instance forwarding, recovery, and explicit save.')
    finally:
        for process in processes:
            if wait(process.handle, 0) != 0:
                terminate(process.handle, 1)
                wait(process.handle, 1000)
            close_handle(process.thread)
            close_handle(process.handle)
        set_desktop(old_desktop)
        close_desktop(desktop)



if __name__ == '__main__':
    import sys
    if not __debug__:
        raise RuntimeError('Ejecutar sin -O')
    exe = Path(sys.argv[1]).resolve(strict=True)
    with TemporaryDirectory(prefix='br-ui-') as location:
        root = Path(location)
        exercise(exe, root)
