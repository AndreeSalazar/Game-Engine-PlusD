# Authoring-only preview of a declared edge. Rust evaluates poses; WPF only
# displays joint positions, the reference plane and diagnostic measurements.
param(
    [Parameter(Mandatory=$true)][string]$Bank,
    [Parameter(Mandatory=$true)][string]$Recipe,
    [Parameter(Mandatory=$true)][string]$Manifest,
    [Parameter(Mandatory=$true)][string]$Evaluator,
    [Parameter(Mandatory=$true)][string]$From,
    [Parameter(Mandatory=$true)][string]$To,
    [ValidateRange(0,1)][double]$SourcePhase=0.35,
    [Nullable[double]]$FloorY,
    [string]$Capture
)
$ErrorActionPreference='Stop'
$Bank=(Get-Item -LiteralPath $Bank).FullName
$Recipe=(Get-Item -LiteralPath $Recipe).FullName
$Manifest=(Get-Item -LiteralPath $Manifest).FullName
$Evaluator=(Get-Item -LiteralPath $Evaluator).FullName
$manifestFile=Get-Item -LiteralPath $Manifest
if($manifestFile.Length -gt 1MB){throw 'Manifest fuera del limite'}
$meta=Get-Content -LiteralPath $Manifest -Raw -Encoding UTF8 | ConvertFrom-Json
if($meta.sha256 -notmatch '^[A-Fa-f0-9]{64}$' -or (Get-FileHash -LiteralPath $Bank -Algorithm SHA256).Hash -ne $meta.sha256){
    throw 'Manifest de otro banco de animacion; no es seguro etiquetar huesos.'
}
$script:Culture=[Globalization.CultureInfo]::InvariantCulture
$script:Data=$null
function Load-Preview([double]$Phase){
    $oldPreference=$ErrorActionPreference
    $temp=Join-Path ([IO.Path]::GetTempPath()) ('plusd-blend-'+[guid]::NewGuid().ToString('N')+'.json')
    try {
        $arguments=@($Bank,$Recipe,$Manifest,$From,$To,$temp,$Phase.ToString($Culture))
        if($null -ne $FloorY){$arguments+=([double]$FloorY).ToString($Culture)}
        $ErrorActionPreference='Continue'
        $result=& $Evaluator @arguments 2>&1
        $code=$LASTEXITCODE
        $ErrorActionPreference=$oldPreference
        if($code -ne 0){throw ('Rust rechazo la transicion: '+($result -join ' '))}
        $file=Get-Item -LiteralPath $temp
        if($file.Length -gt 32MB){throw 'Resultado fuera del presupuesto de preview'}
        $report=Get-Content -LiteralPath $temp -Raw -Encoding UTF8 | ConvertFrom-Json
        $n=@($report.bones).Count
        if($report.version -ne 1 -or $report.fps -ne 60 -or $n -lt 1 -or $n -gt 512 -or $report.parents.Count -ne $n -or $report.source_xyz.Count -ne 3*$n -or $report.frames.Count -lt 2 -or $report.frames.Count -gt 662 -or @($report.probe_joints).Count -gt 4){
            throw 'Dimensiones del preview invalidas'
        }
        for($i=0;$i -lt $n;$i++){
            if([int]$report.parents[$i] -lt -1 -or [int]$report.parents[$i] -ge $n){throw 'Jerarquia de preview invalida'}
        }
        foreach($idx in @($report.probe_joints)){if([int]$idx -lt 0 -or [int]$idx -ge $n){throw 'Sonda de preview invalida'}}
        foreach($frame in $report.frames){
            if($frame.xyz.Count -ne 3*$n -or @($frame.probes).Count -ne @($report.probe_joints).Count -or [int]$frame.clip -lt 0 -or [int]$frame.clip -ge $report.clips.Count){throw 'Cuadro incompleto'}
        }
        $script:Data=$report
    } finally {
        $ErrorActionPreference=$oldPreference
        if(Test-Path -LiteralPath $temp){Remove-Item -LiteralPath $temp}
    }
}
Load-Preview $SourcePhase

Add-Type -AssemblyName PresentationCore,PresentationFramework,WindowsBase
$xaml=@"
<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" Title="PlusD Animation | Vista previa de transicion" Width="1040" Height="760" MinWidth="780" MinHeight="530" WindowStartupLocation="CenterScreen" Background="#101722" Foreground="#e6f0f6">
 <Grid Name="Root" Margin="18" Background="#101722">
  <Grid.RowDefinitions><RowDefinition Height="65"/><RowDefinition Height="*"/><RowDefinition Height="110"/></Grid.RowDefinitions>
  <StackPanel><TextBlock Text="PlusD  /  TRANSITION REVIEW" FontSize="25" FontWeight="SemiBold" Foreground="#53ddeb"/><TextBlock Name="Heading" FontSize="14" Foreground="#97b4c9"/></StackPanel>
  <Grid Grid.Row="1">
   <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="290"/></Grid.ColumnDefinitions>
   <Border CornerRadius="8" BorderThickness="1" BorderBrush="#2d485d" Background="#0b111c" Padding="8" Margin="0,0,12,0">
    <Canvas Name="Canvas" ClipToBounds="True" Background="#0b111c"/>
   </Border>
   <Border Grid.Column="1" CornerRadius="8" BorderThickness="1" BorderBrush="#2d485d" Background="#172334" Padding="14">
    <ScrollViewer VerticalScrollBarVisibility="Auto"><StackPanel>
     <TextBlock Text="POSE DEL DIRECTOR" Foreground="#53ddeb" FontWeight="Bold"/>
     <TextBlock Name="PoseInfo" Margin="0,8" TextWrapping="Wrap" Foreground="#e6f0f6"/>
     <ProgressBar Name="Blend" Height="8" Minimum="0" Maximum="1" Foreground="#53ddeb"/>
     <TextBlock Name="BlendInfo" Margin="0,4,0,16" TextWrapping="Wrap" Foreground="#91adc3"/>
     <TextBlock Text="CONTACTOS DE REFERENCIA" Foreground="#53ddeb" FontWeight="Bold"/>
     <TextBlock Name="FloorInfo" Margin="0,6" TextWrapping="Wrap" Foreground="#91adc3"/>
     <StackPanel Name="Probes"/>
     <TextBlock Margin="0,10,0,0" TextWrapping="Wrap" Foreground="#91adc3" Text="Altura y velocidad XZ de origen articular en espacio modelo. No representan contacto, deslizamiento en mundo ni colision con una escena."/>
     <Separator Margin="0,13"/>
     <TextBlock Text="FASE ORIGEN" Foreground="#53ddeb" FontWeight="Bold"/>
     <Slider Name="Phase" Minimum="0" Maximum="1" TickFrequency="0.01" IsSnapToTickEnabled="False"/>
     <TextBlock Name="PhaseValue" Foreground="#91adc3"/>
     <Button Name="Reload" Margin="0,8,0,0" Content="Evaluar fase en Rust"/>
     <TextBlock Name="ReloadInfo" Margin="0,7" Foreground="#e4b678" TextWrapping="Wrap"/>
    </StackPanel></ScrollViewer>
   </Border>
  </Grid>
  <Border Grid.Row="2" Margin="0,12,0,0" CornerRadius="8" Background="#172334" BorderThickness="1" BorderBrush="#2d485d" Padding="12">
   <Grid>
    <Grid.RowDefinitions><RowDefinition Height="36"/><RowDefinition Height="*"/></Grid.RowDefinitions>
    <StackPanel Orientation="Horizontal">
     <Button Name="Play" Content="Reproducir" Width="100" Margin="0,0,12,0" Background="#53ddeb" Foreground="#10202a" FontWeight="Bold"/>
     <Button Name="Reset" Content="Inicio" Width="62" Margin="0,0,12,0"/>
     <ComboBox Name="View" Width="100" SelectedIndex="0" Margin="0,0,10,0"><ComboBoxItem Content="Frente"/><ComboBoxItem Content="Lateral"/></ComboBox>
     <CheckBox Name="Ghost" Content="Pose origen" Foreground="#e6f0f6" IsChecked="True" VerticalAlignment="Center" Margin="0,0,12,0"/>
     <CheckBox Name="Controls" Content="Controles IK" Foreground="#e6f0f6" VerticalAlignment="Center"/>
    </StackPanel>
    <Grid Grid.Row="1"><Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="210"/></Grid.ColumnDefinitions><Slider Name="Timeline" Minimum="0" TickFrequency="1" IsSnapToTickEnabled="True" Margin="0,0,14,0" VerticalAlignment="Center"/><TextBlock Grid.Column="1" Name="Time" Foreground="#e6f0f6" VerticalAlignment="Center"/></Grid>
   </Grid>
  </Border>
 </Grid>
</Window>
"@
$window=[Windows.Markup.XamlReader]::Parse($xaml)
foreach($name in @('Root','Heading','Canvas','PoseInfo','Blend','BlendInfo','FloorInfo','Probes','Phase','PhaseValue','Reload','ReloadInfo','Play','Reset','View','Ghost','Controls','Timeline','Time')){
    Set-Variable -Name $name -Value $window.FindName($name) -Scope Script
}
function Brush([string]$hex){[Windows.Media.SolidColorBrush]::new([Windows.Media.ColorConverter]::ConvertFromString($hex))}
$script:cyan=Brush '#53ddeb';$script:slate=Brush '#4b697f';$script:ghostColor=Brush '#384d61'
$script:floorColor=Brush '#98754d';$script:probeColors=@((Brush '#65e6c1'),(Brush '#38b69e'),(Brush '#ecb469'),(Brush '#dd8549'))
$script:lines=New-Object 'System.Collections.Generic.List[Windows.Shapes.Line]'
$script:ghostLines=New-Object 'System.Collections.Generic.List[Windows.Shapes.Line]'
$script:dots=New-Object 'System.Collections.Generic.List[Windows.Shapes.Ellipse]'
$script:probeLabels=New-Object 'System.Collections.Generic.List[Windows.Controls.TextBlock]'
$script:range=$null
$script:busy=$false
$script:timer=[Windows.Threading.DispatcherTimer]::new()
$timer.Interval=[TimeSpan]::FromSeconds(1/30)
$script:watch=[Diagnostics.Stopwatch]::new()
$script:playStart=0
function Stop-Play{$timer.Stop();$watch.Stop();$Play.Content='Reproducir'}
function New-Line($brush,[double]$width){
    $l=[Windows.Shapes.Line]::new();$l.Stroke=$brush;$l.StrokeThickness=$width
    $Canvas.Children.Add($l)|Out-Null
    return $l
}
function Initialize-View{
    Stop-Play
    $script:busy=$true
    $Canvas.Children.Clear();$lines.Clear();$ghostLines.Clear();$dots.Clear();$Probes.Children.Clear();$probeLabels.Clear()
    $n=$Data.bones.Count
    $script:ground=New-Line $floorColor 1.5
    for($i=0;$i -lt $n;$i++){$ghostLines.Add((New-Line $ghostColor 1))}
    for($i=0;$i -lt $n;$i++){
        $lines.Add((New-Line $slate 1.25))
        $d=[Windows.Shapes.Ellipse]::new();$d.Width=4;$d.Height=4;$d.Fill=$cyan
        $Canvas.Children.Add($d)|Out-Null;$dots.Add($d)
    }
    for($i=0;$i -lt $Data.probe_joints.Count;$i++){
        $j=[int]$Data.probe_joints[$i]
        $label=[Windows.Controls.TextBlock]::new();$label.Foreground=$probeColors[$i];$label.TextWrapping='Wrap';$label.Margin=[Windows.Thickness]::new(0,5,0,5)
        $Probes.Children.Add($label)|Out-Null;$probeLabels.Add($label)
        $dots[$j].Fill=$probeColors[$i];$dots[$j].Width=9;$dots[$j].Height=9
    }
    $script:range=@{}
    foreach($axis in @(0,2)){
        $loX=[double]::PositiveInfinity;$hiX=[double]::NegativeInfinity
        $loY=[double]$Data.floor_y;$hiY=[double]$Data.floor_y
        # All sampled poses plus origin set a fixed view, never recenter while playing.
        $poses=@($Data.frames|ForEach-Object {,$_.xyz})+@(,$Data.source_xyz)
        foreach($pose in $poses){
            for($i=0;$i -lt $n;$i++){
                if(([string]$Data.bones[$i]).StartsWith('ik_') -and $Data.probe_joints -notcontains $i){continue}
                $x=[double]$pose[3*$i+$axis];$y=[double]$pose[3*$i+1]
                $loX=[Math]::Min($loX,$x);$hiX=[Math]::Max($hiX,$x)
                $loY=[Math]::Min($loY,$y);$hiY=[Math]::Max($hiY,$y)
            }
        }
        $range[$axis]=@($loX,$hiX,$loY,$hiY)
    }
    $Heading.Text=("{0}  ->  {1}   |   60 muestras/s   |   {2} articulaciones" -f $Data.from,$Data.to,$n)
    $FloorInfo.Text=("Plano modelo Y = {0:F3}; {1}" -f $Data.floor_y,$(if($Data.floor_reference -eq 'lowest_bind_foot_or_ball_origin'){'menor origen de pie en bind pose'}elseif($Data.floor_reference -eq 'explicit_model_plane'){'referencia explicita'}else{'sin sondas de pie'}))
    $Phase.Value=$Data.source_phase;$PhaseValue.Text=("{0:P0}" -f $Phase.Value)
    $Timeline.Maximum=$Data.frames.Count-1;$Timeline.Value=0
    $script:busy=$false
    Draw-Pose
}
function Set-Edge($line,$pose,[int]$i,[int]$parent,[int]$axis,[double]$zoom,[double]$midX,[double]$centerX,[double]$bottom,[double]$minY){
    $line.X1=$midX+([double]$pose[3*$parent+$axis]-$centerX)*$zoom
    $line.Y1=$bottom-([double]$pose[3*$parent+1]-$minY)*$zoom
    $line.X2=$midX+([double]$pose[3*$i+$axis]-$centerX)*$zoom
    $line.Y2=$bottom-([double]$pose[3*$i+1]-$minY)*$zoom
}
function Draw-Pose{
    if($busy -or !$range){return}
    $w=$Canvas.ActualWidth;$h=$Canvas.ActualHeight
    if($w -lt 20 -or $h -lt 20){return}
    $index=[int][Math]::Round($Timeline.Value)
    $index=[Math]::Max(0,[Math]::Min($Data.frames.Count-1,$index))
    $frame=$Data.frames[$index];$pose=$frame.xyz
    $axis=if($View.SelectedIndex -eq 1){2}else{0}
    $loX,$hiX,$loY,$hiY=$range[$axis]
    $centerX=($loX+$hiX)/2;$zoom=[Math]::Min($w*0.82/[Math]::Max(0.15,$hiX-$loX),$h*0.85/[Math]::Max(0.15,$hiY-$loY))
    $bottom=$h/2+($hiY-$loY)*$zoom/2;$midX=$w/2
    $ground.X1=12;$ground.X2=$w-12;$ground.Y1=$bottom-([double]$Data.floor_y-$loY)*$zoom;$ground.Y2=$ground.Y1
    for($i=0;$i -lt $Data.bones.Count;$i++){
        $hidden=(!$Controls.IsChecked -and ([string]$Data.bones[$i]).StartsWith('ik_'))
        $parent=[int]$Data.parents[$i]
        $parentHidden=$parent -ge 0 -and !$Controls.IsChecked -and ([string]$Data.bones[$parent]).StartsWith('ik_')
        $dots[$i].Visibility=if($hidden){'Collapsed'}else{'Visible'}
        $showEdge=(!$hidden -and !$parentHidden -and $parent -ge 0)
        $lines[$i].Visibility=if($showEdge){'Visible'}else{'Collapsed'}
        $ghostLines[$i].Visibility=if($showEdge -and $Ghost.IsChecked){'Visible'}else{'Collapsed'}
        if(!$hidden){
            $x=$midX+([double]$pose[3*$i+$axis]-$centerX)*$zoom
            $y=$bottom-([double]$pose[3*$i+1]-$loY)*$zoom
            [Windows.Controls.Canvas]::SetLeft($dots[$i],$x-$dots[$i].Width/2)
            [Windows.Controls.Canvas]::SetTop($dots[$i],$y-$dots[$i].Height/2)
        }
        if($showEdge){
            Set-Edge $lines[$i] $pose $i $parent $axis $zoom $midX $centerX $bottom $loY
            if($Ghost.IsChecked){Set-Edge $ghostLines[$i] $Data.source_xyz $i $parent $axis $zoom $midX $centerX $bottom $loY}
        }
    }
    $PoseInfo.Text=("Clip: {0}   |   fase {1:P0}" -f $Data.clips[[int]$frame.clip],$frame.base_phase)
    $percent=if($Data.fade_seconds -le 0){1}else{[Math]::Min(1.0,[double]$frame.time/[double]$Data.fade_seconds)}
    $Blend.Value=$percent;$BlendInfo.Text=("Tiempo de fundido: {0:P0} de {1:F3} s; fase destino inicial {2:P0}" -f $percent,$Data.fade_seconds,$Data.target_phase)
    for($i=0;$i -lt $probeLabels.Count;$i++){
        $j=[int]$Data.probe_joints[$i];$sample=$frame.probes[$i]
        $probeLabels[$i].Text=("{0}: h {1:+0.000;-0.000;0.000} u  |  vXZ {2:F3} u/s" -f $Data.bones[$j],$sample.height,$sample.horizontal_speed)
    }
    $Time.Text=("Frame {0}/{1}  |  {2:F2} s" -f $index,($Data.frames.Count-1),$frame.time)
}
$timer.Add_Tick({
    $v=$playStart+[int][Math]::Floor($watch.Elapsed.TotalSeconds*$Data.fps)
    if($v -ge $Timeline.Maximum){$Timeline.Value=$Timeline.Maximum;Stop-Play}else{$Timeline.Value=$v}
})
$Play.Add_Click({
    if($timer.IsEnabled){Stop-Play;return}
    if($Timeline.Value -ge $Timeline.Maximum){$Timeline.Value=0}
    $script:playStart=[int]$Timeline.Value;$watch.Restart();$Play.Content='Pausa';$timer.Start()
})
$Reset.Add_Click({Stop-Play;$Timeline.Value=0})
$Timeline.Add_ValueChanged({Draw-Pose})
$Canvas.Add_SizeChanged({Draw-Pose})
$View.Add_SelectionChanged({Draw-Pose})
$Ghost.Add_Click({Draw-Pose})
$Controls.Add_Click({Draw-Pose})
$Phase.Add_ValueChanged({$PhaseValue.Text=("{0:P0}" -f $Phase.Value)})
$Reload.Add_Click({
    Stop-Play;$Reload.IsEnabled=$false;$ReloadInfo.Text='Evaluando...'
    try{Load-Preview ([double]$Phase.Value);Initialize-View;$ReloadInfo.Text='Evaluado en Rust'}catch{$ReloadInfo.Text=$_.Exception.Message}finally{$Reload.IsEnabled=$true}
})
Initialize-View
if($Capture){
    # Offscreen evidence: display the middle of the blend, not a fake skeleton.
    $Root.Measure([Windows.Size]::new(1004,724));$Root.Arrange([Windows.Rect]::new(0,0,1004,724));$Root.UpdateLayout()
    $Timeline.Value=[Math]::Min($Timeline.Maximum,[Math]::Round([double]$Data.fade_seconds*$Data.fps/2))
    Draw-Pose;$Root.UpdateLayout()
    $bitmap=[Windows.Media.Imaging.RenderTargetBitmap]::new(1004,724,96,96,[Windows.Media.PixelFormats]::Pbgra32);$bitmap.Render($Root)
    $encoder=[Windows.Media.Imaging.PngBitmapEncoder]::new();$encoder.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($bitmap))
    $stream=[IO.File]::Open($Capture,[IO.FileMode]::CreateNew);try{$encoder.Save($stream)}finally{$stream.Dispose()}
    Write-Output ("PREVIEW VALID | {0} -> {1} | {2} frames | {3} contact probes" -f $Data.from,$Data.to,$Data.frames.Count,$Data.probe_joints.Count)
}else{
    $window.Add_Closing({Stop-Play})
    $window.ShowDialog()|Out-Null
}
