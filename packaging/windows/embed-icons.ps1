param(
    [Parameter(Mandatory = $true)]
    [string[]] $Executables,
    [string] $IconPath = (Join-Path $PSScriptRoot '..\..\vibedrop.ico')
)

$ErrorActionPreference = 'Stop'

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

public static class VibeDropResourceWriter {
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    public static extern IntPtr BeginUpdateResource(string fileName, bool deleteExistingResources);

    [DllImport("kernel32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static extern bool UpdateResource(IntPtr update, IntPtr type, IntPtr name, ushort language, byte[] data, uint size);

    [DllImport("kernel32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static extern bool EndUpdateResource(IntPtr update, bool discard);
}
'@

$iconBytes = [System.IO.File]::ReadAllBytes((Resolve-Path -LiteralPath $IconPath))
if ($iconBytes.Length -lt 6 -or [BitConverter]::ToUInt16($iconBytes, 0) -ne 0 -or [BitConverter]::ToUInt16($iconBytes, 2) -ne 1) {
    throw "'$IconPath' is not a valid ICO file."
}

$reader = [System.IO.BinaryReader]::new([System.IO.MemoryStream]::new($iconBytes))
$count = [int]([BitConverter]::ToUInt16($iconBytes, 4))
if ($count -lt 1) {
    throw "'$IconPath' contains no icon images."
}

$images = @()
for ($index = 0; $index -lt $count; $index++) {
    $reader.BaseStream.Position = 6 + 16 * $index
    $entry = $reader.ReadBytes(16)
    $size = [int]([BitConverter]::ToUInt32($entry, 8))
    $offset = [int]([BitConverter]::ToUInt32($entry, 12))
    if ($size -lt 1 -or $offset -lt 0 -or ($offset + $size) -gt $iconBytes.Length) {
        throw "The ICO image entry $index is outside the file bounds."
    }
    $images += ,@{ Entry = $entry; Data = [byte[]]$iconBytes[$offset..($offset + $size - 1)] }
}

foreach ($executable in $Executables) {
    $path = (Resolve-Path -LiteralPath $executable).Path
    $update = [VibeDropResourceWriter]::BeginUpdateResource($path, $false)
    if ($update -eq [IntPtr]::Zero) {
        throw "Could not open '$path' for icon update (Win32 $([Runtime.InteropServices.Marshal]::GetLastWin32Error()))."
    }

    $completed = $false
    try {
        $groupStream = [System.IO.MemoryStream]::new()
        $groupWriter = [System.IO.BinaryWriter]::new($groupStream)
        $groupWriter.Write([UInt16]0)
        $groupWriter.Write([UInt16]1)
        $groupWriter.Write([UInt16]$count)

        for ($index = 0; $index -lt $count; $index++) {
            $image = $images[$index]
            $id = [UInt16]($index + 1)
            $data = [byte[]]$image.Data
            if (-not [VibeDropResourceWriter]::UpdateResource($update, [IntPtr]3, [IntPtr]$id, [UInt16]0x0409, $data, [UInt32]$data.Length)) {
                throw "Could not write icon image $index to '$path' (Win32 $([Runtime.InteropServices.Marshal]::GetLastWin32Error()))."
            }

            $groupWriter.Write([byte[]]$image.Entry[0..7])
            $groupWriter.Write([BitConverter]::GetBytes([UInt32]$data.Length))
            $groupWriter.Write([BitConverter]::GetBytes($id))
        }

        $groupData = $groupStream.ToArray()
        if (-not [VibeDropResourceWriter]::UpdateResource($update, [IntPtr]14, [IntPtr]1, [UInt16]0x0409, $groupData, [UInt32]$groupData.Length)) {
            throw "Could not write the icon group to '$path' (Win32 $([Runtime.InteropServices.Marshal]::GetLastWin32Error()))."
        }
        if (-not [VibeDropResourceWriter]::EndUpdateResource($update, $false)) {
            throw "Could not finish updating '$path' (Win32 $([Runtime.InteropServices.Marshal]::GetLastWin32Error()))."
        }
        $completed = $true
        Write-Output "Embedded VibeDrop icon: $path"
    }
    finally {
        if (-not $completed) {
            [void][VibeDropResourceWriter]::EndUpdateResource($update, $true)
        }
    }
}
