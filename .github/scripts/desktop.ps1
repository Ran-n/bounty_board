<#
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 10:23:13.151632
+ Revised: 	2026/12/22 10:23:13.151632
#>

# A desktop the tests' window fits in, at the scale the rendered baselines were drawn at: a GitHub-hosted runner's
# desktop may be as small as 1024 x 768, where the window (1180 wide) can't take the sizes the tests ask for, nor be
# dragged by 80 x 30. It is set to 1920 x 1080 when smaller, and the step fails unless it is at 100 % (96 dpi).
# Run by the rust and desktop-real workflows before any test that opens the window.

Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class Display {
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    public struct DEVMODE {
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string dmDeviceName;
        public short dmSpecVersion, dmDriverVersion, dmSize, dmDriverExtra;
        public int dmFields, dmPositionX, dmPositionY, dmDisplayOrientation, dmDisplayFixedOutput;
        public short dmColor, dmDuplex, dmYResolution, dmTTOption, dmCollate;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string dmFormName;
        public short dmLogPixels;
        public int dmBitsPerPel, dmPelsWidth, dmPelsHeight, dmDisplayFlags, dmDisplayFrequency;
        public int dmICMMethod, dmICMIntent, dmMediaType, dmDitherType, dmReserved1, dmReserved2;
        public int dmPanningWidth, dmPanningHeight;
    }
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    static extern bool EnumDisplaySettings(string device, int mode, ref DEVMODE found);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    static extern int ChangeDisplaySettings(ref DEVMODE mode, int flags);
    [DllImport("user32.dll")]
    static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport("user32.dll")]
    static extern int GetDpiForSystem();
    // Windows tells a caller that isn't DPI-aware 96 dpi whatever the scale, and PowerShell isn't: this thread
    // becomes per-monitor aware (DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, -4) first, then asks.
    public static int Dpi() {
        var before = SetThreadDpiAwarenessContext(new IntPtr(-4));
        if (before == IntPtr.Zero) { throw new Exception("Windows refused to make this thread DPI-aware"); }
        try { return GetDpiForSystem(); } finally { SetThreadDpiAwarenessContext(before); }
    }
    static DEVMODE Now() {
        var mode = new DEVMODE();
        mode.dmSize = (short)Marshal.SizeOf(typeof(DEVMODE));
        if (!EnumDisplaySettings(null, -1, ref mode)) { throw new Exception("Windows didn't say how the desktop is set"); }
        return mode;
    }
    public static int[] Size() { var mode = Now(); return new[] { mode.dmPelsWidth, mode.dmPelsHeight }; }
    // DISP_CHANGE_SUCCESSFUL is 0; DM_PELSWIDTH | DM_PELSHEIGHT.
    public static int Resize(int width, int height) {
        var mode = Now();
        mode.dmPelsWidth = width;
        mode.dmPelsHeight = height;
        mode.dmFields = 0x80000 | 0x100000;
        return ChangeDisplaySettings(ref mode, 0);
    }
}
"@
$size = [Display]::Size()
Write-Output "the desktop: $($size[0]) x $($size[1]) at $([Display]::Dpi()) dpi"
if ($size[0] -lt 1920 -or $size[1] -lt 1080) {
  $answer = [Display]::Resize(1920, 1080)
  if ($answer -ne 0) {
    Write-Output "::error::Windows refused a desktop of 1920 x 1080 (ChangeDisplaySettings answered $answer)"
    exit 1
  }
}
$size = [Display]::Size()
$dpi = [Display]::Dpi()
Write-Output "now: $($size[0]) x $($size[1]) at $dpi dpi"
if ($dpi -ne 96) {
  Write-Output "::error::the desktop is at $dpi dpi: the tests run at 100 % (96 dpi) only"
  exit 1
}
