[CmdletBinding()]
param()
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
$root=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$tools=Join-Path $root 'tools'
$files=@(Get-ChildItem -LiteralPath $tools -Recurse -File)
foreach($file in $files){
    $text=[IO.File]::ReadAllText($file.FullName)
    if($file.Extension -eq '.ps1'){
        $tokens=$null;$errors=$null
        [void][System.Management.Automation.Language.Parser]::ParseFile($file.FullName,[ref]$tokens,[ref]$errors)
        if($errors.Count){throw "Invalid PowerShell: $($file.FullName): $($errors[0].Message)"}
        foreach($m in [regex]::Matches($text,'Join-Path \$PSScriptRoot ''(?<up>\.(?:\.|/|\\)+)''')){
            $resolved=(Resolve-Path -LiteralPath (Join-Path $file.DirectoryName $m.Groups['up'].Value)).Path
            if($resolved -ne $root){throw "Wrong repository root: $($file.FullName)"}
        }
    }elseif($file.Extension -eq '.cmd'){
        foreach($m in [regex]::Matches($text,'(?im)call "%~dp0([^"]+)"')){
            if(!(Test-Path -LiteralPath (Join-Path $file.DirectoryName $m.Groups[1].Value) -PathType Leaf)){
                throw "Broken launcher dependency: $($file.FullName)"
            }
        }
        foreach($m in [regex]::Matches($text,'(?im)pushd "%~dp0([^"]+)"')){
            $resolved=(Resolve-Path -LiteralPath (Join-Path $file.DirectoryName $m.Groups[1].Value)).Path
            if($resolved -ne $root){throw "Wrong launcher repository root: $($file.FullName)"}
        }
    }elseif($file.Extension -eq '.mjs'){
        foreach($m in [regex]::Matches($text,'from "(\./[^"]+)"')){
            if(!(Test-Path -LiteralPath (Join-Path $file.DirectoryName $m.Groups[1].Value) -PathType Leaf)){
                throw "Broken JS import: $($file.FullName)"
            }
        }
        node --check $file.FullName
        if($LASTEXITCODE){throw "Invalid JavaScript: $($file.FullName)"}
    }elseif($file.Extension -eq '.py'){
        python -B -c "import ast, pathlib, sys; ast.parse(pathlib.Path(sys.argv[1]).read_text(encoding='utf-8'))" $file.FullName
        if($LASTEXITCODE){throw "Invalid Python: $($file.FullName)"}
    }
}
# Check concrete tool-path references, not generic folder mentions.
Push-Location -LiteralPath $root
try{
    $tracked=@(git -c core.quotepath=false ls-files -- '*.md' '*.ps1' '*.cmd' '*.mjs' '*.rs' '*.toml' '*.yml' '*.yaml' '*.json')
    if($LASTEXITCODE){throw 'Git inventory failed.'}
    $count=0
    foreach($rel in $tracked){
        $path=Join-Path $root $rel
        if(!(Test-Path -LiteralPath $path -PathType Leaf)){continue}
        $text=[IO.File]::ReadAllText($path)
        foreach($m in [regex]::Matches($text,'tools[\\/]+(?:[A-Za-z0-9_.-]+[\\/]+)*[A-Za-z0-9_.-]+\.(?:ps1|cmd|mjs|py)\b')){
            $ref=$m.Value -replace '[\\/]+','/'
            if(!(Test-Path -LiteralPath (Join-Path $root $ref) -PathType Leaf)){
                throw "Missing referenced tool '$ref' in '$rel'"
            }
            $count++
        }
    }
    "PASS: $($files.Count) tool files; $count concrete references, syntax, imports and launcher roots."
}finally{Pop-Location}
