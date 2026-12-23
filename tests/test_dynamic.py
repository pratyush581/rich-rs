"""The dynamic renderables: ProgressBar, Spinner, Live."""

import time

import pytest

import rich_rs


def _wait_running(obj, timeout: float = 2.0) -> bool:
    """Poll until obj.running is true (the driver thread may need a tick)."""
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if obj.running:
            return True
        time.sleep(0.005)
    return obj.running


# ---------------------------------------------------------------- ProgressBar


def test_progress_bar_renders_line():
    bar = rich_rs.ProgressBar(100, "Downloading")
    bar.advance(45)
    out = bar.render(80)
    assert "Downloading" in out
    assert "━" in out
    assert "45%" in out


def test_progress_bar_pulse():
    bar = rich_rs.ProgressBar()  # total=None -> pulse bar
    out = bar.render(40)
    assert out.count("━") == 40
    assert "%" not in out


def test_progress_bar_state():
    bar = rich_rs.ProgressBar(200, "State")
    assert bar.total == 200
    assert bar.completed == 0
    assert bar.percentage == 0.0
    assert not bar.finished
    bar.advance(50)
    assert bar.completed == 50
    assert bar.percentage == 25.0
    bar.advance_to(999)  # clamps at total
    assert bar.completed == 200
    assert bar.finished
    assert bar.percentage == 100.0


def test_progress_bar_set_description():
    bar = rich_rs.ProgressBar(10)
    bar.set_description("Renamed")
    assert "Renamed" in bar.render(60)


def test_progress_bar_finished_style():
    bar = rich_rs.ProgressBar(4)
    bar.advance(4)
    out = bar.render(20)
    # bar.finished = rgb(114,156,31) -> truecolor escape
    assert "38;2;114;156;31" in out


# -------------------------------------------------------------------- Spinner


def test_spinner_frame():
    sp = rich_rs.Spinner("Working")
    out = sp.render(0)
    assert "⠋" in out
    assert "Working" in out
    assert sp.frame_count == 10
    assert sp.text == "Working"


def test_spinner_frames_advance():
    sp = rich_rs.Spinner("W")
    first = sp.render()
    second = sp.render()
    assert first != second  # internal counter animates


def test_spinner_thread(capfd):
    sp = rich_rs.Spinner("Threaded")
    sp.start()
    assert _wait_running(sp)
    time.sleep(0.25)
    sp.stop()
    assert not sp.running
    out, _ = capfd.readouterr()
    assert "⠋" in out
    assert "Threaded" in out
    assert "\x1b[?25l" in out  # cursor hidden
    assert "\x1b[?25h" in out  # cursor shown
    assert "\x1b[2K" in out  # line cleared between frames


def test_spinner_context_manager(capfd):
    with rich_rs.Spinner("CM"):
        time.sleep(0.15)
    out, _ = capfd.readouterr()
    assert "⠋" in out
    assert "CM" in out


def test_spinner_thread_restart(capfd):
    # start/stop/start again: the second start must respawn the thread.
    # Sleep after each start so the thread lands at least one frame (80ms
    # interval) before stop() joins it.
    sp = rich_rs.Spinner("Restart")
    sp.start()
    assert _wait_running(sp)
    time.sleep(0.1)
    sp.stop()
    sp.start()
    assert _wait_running(sp)
    time.sleep(0.1)
    sp.stop()
    out, _ = capfd.readouterr()
    assert out.count("Restart") >= 2


# ----------------------------------------------------------------------- Live


def test_live_frame_and_diff(capfd):
    bar = rich_rs.ProgressBar(10, "Working")
    bar.advance(5)
    live = rich_rs.Live(60)
    live.add(bar)
    frame = live.render()
    assert "Working" in frame
    assert "━" in frame
    first = live.diff()
    assert "━" in first
    assert not first.startswith("\x1b[1A")  # no cursor-up on frame one
    second = live.diff()
    assert second.startswith("\x1b[1A\x1b[1G\x1b[J")  # diff redraw
    assert "Working" in second


def test_live_adds_text_and_table(capfd):
    live = rich_rs.Live(60)
    live.add("[bold]hi[/]")
    table = rich_rs.Table()
    table.add_column("A")
    table.add_row(["1"])
    live.add(table)
    frame = live.render()
    assert "hi" in frame
    assert "\x1b[1m" in frame  # bold from markup
    assert "A" in frame


def test_live_shared_progress():
    # The bar is shared: advancing from Python is visible to the live display.
    bar = rich_rs.ProgressBar(10, "Shared")
    live = rich_rs.Live(60)
    live.add(bar)
    assert "0%" in live.render()
    bar.advance(10)
    assert "100%" in live.render()


def test_live_driver_thread(capfd):
    bar = rich_rs.ProgressBar(20, "Threaded")
    live = rich_rs.Live(60)
    live.add(bar)
    live.start(30.0)
    assert _wait_running(live)
    time.sleep(0.15)
    live.stop()
    assert not live.running
    out, _ = capfd.readouterr()
    assert out.count("Threaded") >= 2  # multiple frames -> diff codes appear


def test_live_refresh_writes_stdout(capfd):
    bar = rich_rs.ProgressBar(10, "Refresh")
    live = rich_rs.Live(60)
    live.add(bar)
    live.refresh()
    live.refresh()
    out, _ = capfd.readouterr()
    assert out.count("Refresh") >= 2


def test_live_context_manager(capfd):
    bar = rich_rs.ProgressBar(10, "CM")
    live = rich_rs.Live(60)
    live.add(bar)
    # The driver defaults to rich's 4 Hz — 0.6s lands at least two frames.
    with live:
        assert _wait_running(live)
        time.sleep(0.6)
    assert not live.running
    out, _ = capfd.readouterr()
    assert out.count("CM") >= 2


def test_live_add_type_error():
    live = rich_rs.Live(40)
    with pytest.raises(TypeError):
        live.add(123)


# --------------------------------------------------------------------- Console


def test_console_print_dynamic(capfd):
    console = rich_rs.Console()
    bar = rich_rs.ProgressBar(10, "P")
    bar.advance(5)
    console.print(bar)
    console.print(rich_rs.Spinner("S"))
    live = rich_rs.Live(40)
    live.add(bar)
    console.print(live)
    out, _ = capfd.readouterr()
    assert "P" in out
    assert "⠋" in out
    assert "━" in out


def test_print_type_error(capfd):
    console = rich_rs.Console()
    with pytest.raises(TypeError):
        console.print(123)