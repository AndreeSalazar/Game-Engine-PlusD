# The native inspector displays poses already evaluated by plusd-animation.
# It has no animation evaluator, gameplay logic, external dependencies or network.
param(
    [Parameter(Mandatory=$true)][string]$Preview,
    [string]$Clip,
    [string]$Manifest,
    [string]$Capture
)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName PresentationCore,PresentationFramework,WindowsBase
$file=Get-Item -LiteralPath $Preview
if($file.Length -gt 128MB){throw 'Preview exceeds size limit'}
$script:Data=Get-Content -LiteralPath $file.FullName -Raw -Encoding UTF8 | ConvertFrom-Json
if($Data.fps -lt 1 -or $Data.fps -gt 120 -or $Data.nodes -lt 1 -or $Data.nodes -gt 512 -or $Data.parents.Count -ne $Data.nodes -or $Data.clips.Count -lt 1 -or $Data.clips.Count -gt 128){throw 'Invalid preview dimensions'}
$script:BoneNames=$null
if($Manifest){
    $meta=Get-Content -LiteralPath $Manifest -Raw -Encoding UTF8 | ConvertFrom-Json
    if($meta.bones.Count -ne $Data.nodes){throw 'Manifest skeleton mismatch'}
    $script:BoneNames=$meta.bones
}
foreach($entry in $Data.clips){
    if($entry.frames.Count -lt 2 -or $entry.frames.Count -gt 4096){throw 'Invalid frame count'}
    if($entry.frames[0].Count -ne 3*$Data.nodes -or $entry.frames[-1].Count -ne 3*$Data.nodes){throw 'Invalid pose data'}
}
$xaml=@"
<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" Title="PlusD Animation | Director Inspector" Width="1120" Height="700" MinWidth="800" MinHeight="500" WindowStartupLocation="CenterScreen" Background="#101722" Foreground="#E6F0F6">
 <Grid Name="Root" Margin="16" Background="#101722">
  <Grid.RowDefinitions><RowDefinition Height="62"/><RowDefinition Height="*"/><RowDefinition Height="112"/></Grid.RowDefinitions>
  <StackPanel Grid.Row="0"><TextBlock Text="PlusD  /  ANIMATION DIRECTOR" FontSize="25" FontWeight="SemiBold" Foreground="#53DDEB"/><TextBlock Name="Summary" Text="Biblioteca Blender | Preview de esqueleto evaluada por Rust" Foreground="#8FA7BE" FontSize="13"/></StackPanel>
  <Grid Grid.Row="1">
   <Grid.ColumnDefinitions><ColumnDefinition Width="298"/><ColumnDefinition Width="*"/></Grid.ColumnDefinitions>
   <Border Background="#172334" BorderBrush="#2A4157" BorderThickness="1" CornerRadius="8" Padding="12" Margin="0,0,10,0">
    <DockPanel>
     <TextBlock DockPanel.Dock="Top" Text="BIBLIOTECA DE CLIPS" FontWeight="Bold" Foreground="#53DDEB" Margin="0,0,0,12"/>
     <ListBox Name="Clips" Background="#172334" Foreground="#DDEAF2" BorderThickness="0" FontSize="12"/>
    </DockPanel>
   </Border>
   <Border Grid.Column="1" Background="#0B111C" BorderBrush="#2A4157" BorderThickness="1" CornerRadius="8" Padding="12">
    <Grid>
     <Grid.RowDefinitions><RowDefinition Height="32"/><RowDefinition Height="*"/><RowDefinition Height="30"/></Grid.RowDefinitions>
     <TextBlock Name="Current" Text="CLIP" Foreground="#DDEAF2" FontSize="15" FontWeight="SemiBold"/>
     <Canvas Grid.Row="1" Name="Skeleton" ClipToBounds="True" Background="#0B111C"/>
     <TextBlock Grid.Row="2" Name="Seam" Foreground="#A3B9CD" FontSize="12" VerticalAlignment="Center"/>
    </Grid>
   </Border>
  </Grid>
  <Border Grid.Row="2" Background="#172334" BorderBrush="#2A4157" BorderThickness="1" CornerRadius="8" Padding="12" Margin="0,10,0,0">
   <Grid>
    <Grid.RowDefinitions><RowDefinition Height="35"/><RowDefinition Height="35"/></Grid.RowDefinitions>
    <StackPanel Orientation="Horizontal">
     <Button Name="Play" Content="Reproducir" Width="112" Margin="0,0,10,0" Background="#53DDEB" Foreground="#10202A" FontWeight="Bold"/>
     <Button Name="Reset" Content="Inicio" Width="68" Margin="0,0,10,0"/>
     <CheckBox Name="Loop" Content="Bucle" IsChecked="True" Foreground="#E6F0F6" VerticalAlignment="Center" Margin="0,0,14,0"/>
     <ComboBox Name="View" Width="95" SelectedIndex="0" Margin="0,0,14,0"><ComboBoxItem Content="Frente"/><ComboBoxItem Content="Lateral"/></ComboBox>
     <CheckBox Name="Controls" Content="Controles IK" Foreground="#E6F0F6" VerticalAlignment="Center" Margin="0,0,14,0"/><TextBlock Name="Time" VerticalAlignment="Center" Foreground="#E6F0F6"/>
    </StackPanel>
    <Slider Grid.Row="1" Name="Timeline" Minimum="0" Maximum="1" TickFrequency="1" IsSnapToTickEnabled="True" VerticalAlignment="Center"/>
   </Grid>
  </Border>
 </Grid>
</Window>
"@
$window=[Windows.Markup.XamlReader]::Parse($xaml)
$script:Root=$window.FindName('Root')
$script:List=$window.FindName('Clips')
$script:Canvas=$window.FindName('Skeleton')
$script:Timeline=$window.FindName('Timeline')
$script:Time=$window.FindName('Time')
$script:Current=$window.FindName('Current')
$script:Seam=$window.FindName('Seam')
$script:View=$window.FindName('View')
$script:Loop=$window.FindName('Loop')
$script:Play=$window.FindName('Play')
$script:Controls=$window.FindName('Controls')
$script:Summary=$window.FindName('Summary')
$script:Summary.Text="$($Data.clips.Count) clips  |  $($Data.nodes) articulaciones  |  $($Data.fps) Hz  |  poses Rust, inspección local"
$script:Index=0
$script:Lines=@()
$script:Dots=@()
$cyan=[Windows.Media.SolidColorBrush]::new([Windows.Media.ColorConverter]::ConvertFromString('#55C7D1'))
$gold=[Windows.Media.SolidColorBrush]::new([Windows.Media.ColorConverter]::ConvertFromString('#F8BF67'))
$gray=[Windows.Media.SolidColorBrush]::new([Windows.Media.ColorConverter]::ConvertFromString('#33485C'))
$script:Ground=[Windows.Shapes.Line]::new();$Ground.Stroke=$gray;$Ground.StrokeThickness=1;$Canvas.Children.Add($Ground)|Out-Null
for($i=0;$i -lt $Data.nodes;$i++){
    $line=[Windows.Shapes.Line]::new();$line.Stroke=$cyan;$line.StrokeThickness=1.5;$line.StrokeStartLineCap='Round';$line.StrokeEndLineCap='Round'
    $Canvas.Children.Add($line)|Out-Null;$script:Lines+=,$line
    $dot=[Windows.Shapes.Ellipse]::new();$dot.Width=4;$dot.Height=4;$dot.Fill=$gold;$Canvas.Children.Add($dot)|Out-Null;$script:Dots+=,$dot
}
function Draw-Pose {
    $clip0=$Data.clips[$Index];$frame=[int][Math]::Round($Timeline.Value);$frame=[Math]::Min($clip0.frames.Count-1,[Math]::Max(0,$frame))
    $values=$clip0.frames[$frame]
    $ref=$clip0.frames[0]
    $w=$Canvas.ActualWidth;$h=$Canvas.ActualHeight
    if($w -lt 20 -or $h -lt 20){return}
    $axis=if($View.SelectedIndex -eq 1){2}else{0}
    $minY=[double]::PositiveInfinity;$maxY=[double]::NegativeInfinity;$minX=[double]::PositiveInfinity;$maxX=[double]::NegativeInfinity
    for($i=0;$i -lt $Data.nodes;$i++){
        $x=[double]$ref[3*$i+$axis];$y=[double]$ref[3*$i+1]
        $minX=[Math]::Min($minX,$x);$maxX=[Math]::Max($maxX,$x);$minY=[Math]::Min($minY,$y);$maxY=[Math]::Max($maxY,$y)
    }
    $center=($minX+$maxX)/2;$range=[Math]::Max(0.1,$maxY-$minY)
    $zoom=[Math]::Min($h*0.76/$range,$w*0.80/[Math]::Max(0.5,$maxX-$minX))
    $bottom=$h*0.88
    $Ground.X1=$w*0.1;$Ground.X2=$w*0.9;$Ground.Y1=$bottom;$Ground.Y2=$bottom
    for($i=0;$i -lt $Data.nodes;$i++){
        $hidden=$BoneNames -and !$Controls.IsChecked -and ([string]$BoneNames[$i]).StartsWith("ik_")
        $Dots[$i].Visibility=if($hidden){'Collapsed'}else{'Visible'}
        if($hidden){$Lines[$i].Visibility='Collapsed';continue}
        $x=$w/2+([double]$values[3*$i+$axis]-$center)*$zoom;$y=$bottom-([double]$values[3*$i+1]-$minY)*$zoom
        [Windows.Controls.Canvas]::SetLeft($Dots[$i],$x-2);[Windows.Controls.Canvas]::SetTop($Dots[$i],$y-2)
        $parent=[int]$Data.parents[$i]
        if($parent -ge 0 -and $parent -lt $Data.nodes){
            $Lines[$i].Visibility='Visible'
            $Lines[$i].X1=$w/2+([double]$values[3*$parent+$axis]-$center)*$zoom
            $Lines[$i].Y1=$bottom-([double]$values[3*$parent+1]-$minY)*$zoom
            $Lines[$i].X2=$x;$Lines[$i].Y2=$y
        }else{$Lines[$i].Visibility='Collapsed'}
    }
    $Time.Text=("Frame {0}/{1}  |  {2:F2}/{3:F2} s" -f $frame,($clip0.frames.Count-1),($frame/$Data.fps),$clip0.duration)
}
function Select-Clip {
    if($List.SelectedIndex -lt 0){return}
    $script:Index=$List.SelectedIndex;$c=$Data.clips[$Index]
    $Current.Text=$c.name
    $Seam.Text=("Cierre de ciclo: TR {0:F5}  |  rot {1:F5} rad  |  escala {2:F5}" -f $c.seam[0],$c.seam[1],$c.seam[2])
    $Timeline.Maximum=$c.frames.Count-1;$Timeline.Value=0;Draw-Pose
}
$script:Timer=[Windows.Threading.DispatcherTimer]::new()
$Timer.Interval=[TimeSpan]::FromSeconds(1.0/$Data.fps)
$Timer.Add_Tick({
    if($Timeline.Value -ge $Timeline.Maximum){
        if($Loop.IsChecked){$Timeline.Value=0}else{$Timer.Stop();$Play.Content='Reproducir'}
    }else{$Timeline.Value=$Timeline.Value+1}
})
$Play.Add_Click({if($Timer.IsEnabled){$Timer.Stop();$Play.Content='Reproducir'}else{$Timer.Start();$Play.Content='Pausar'}})
$window.FindName('Reset').Add_Click({$Timeline.Value=0})
$Timeline.Add_ValueChanged({Draw-Pose})
$View.Add_SelectionChanged({Draw-Pose})
$Canvas.Add_SizeChanged({Draw-Pose})
$Controls.Add_Checked({Draw-Pose});$Controls.Add_Unchecked({Draw-Pose})
$List.Add_SelectionChanged({Select-Clip})
foreach($c in $Data.clips){$List.Items.Add($c.name)|Out-Null}
$selected=0
if($Clip){for($i=0;$i -lt $Data.clips.Count;$i++){if($Data.clips[$i].name -ceq $Clip){$selected=$i;break}}}
$List.SelectedIndex=$selected
$List.ScrollIntoView($List.SelectedItem)
if($Capture){
    $Root.Measure([Windows.Size]::new(1088,652))
    $Root.Arrange([Windows.Rect]::new(0,0,1088,652))
    $Root.UpdateLayout();$Timeline.Value=[Math]::Floor($Timeline.Maximum*0.35);Draw-Pose;$Root.UpdateLayout()
    $bitmap=[Windows.Media.Imaging.RenderTargetBitmap]::new(1088,652,96,96,[Windows.Media.PixelFormats]::Pbgra32)
    $bitmap.Render($Root)
    $encoder=[Windows.Media.Imaging.PngBitmapEncoder]::new();$encoder.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($bitmap))
    $stream=[IO.File]::Open($Capture,[IO.FileMode]::CreateNew)
    try{$encoder.Save($stream)}finally{$stream.Dispose()}
    Write-Output "INSPECTOR $($Data.clips.Count) clips, $($Lines.Count) joints; frame $($Timeline.Value), $($Current.Text)"
}else{
    $window.Add_Closed({$Timer.Stop()});$window.ShowDialog()|Out-Null
}