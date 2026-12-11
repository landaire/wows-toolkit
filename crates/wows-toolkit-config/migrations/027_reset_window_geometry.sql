-- Window geometry is kept under `window_geometry`. A `window_sizes` row can
-- hold the geometry of a minimized or maximized window, which opens the
-- window off every output or larger than the screen.
DELETE FROM settings WHERE key = 'window_sizes';
