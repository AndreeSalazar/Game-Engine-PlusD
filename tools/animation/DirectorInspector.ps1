# The native inspector displays poses already evaluated by plusd-animation.
# It has no animation evaluator, gameplay logic, external dependencies or network.
param(
    [Parameter(Mandatory=$true)][string]$Preview,
    [string]$Clip,
    [string]$Manifest,
    [string]$Capture,
    [string]$MeshDirectory,
    [string]$MeshExporter,
    [string]$Bank,
    [string]$Mesh,
    [string]$Skin,
    [switch]$StartMesh,
    [string]$GraphLauncher
)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName PresentationCore,PresentationFramework,WindowsBase
$file=Get-Item -LiteralPath $Preview
if($file.Length -gt 128MB){throw 'Preview exceeds size limit'}
$script:Data=Get-Content -LiteralPath $file.FullName -Raw -Encoding UTF8 | ConvertFrom-Json
if($Data.fps -lt 1 -or $Data.fps -gt 120 -or $Data.nodes -lt 1 -or $Data.nodes -gt 512 -or $Data.parents.Count -ne $Data.nodes -or $Data.clips.Count -lt 1 -or $Data.clips.Count -gt 128){throw 'Invalid preview dimensions'}
# Cache identity follows bank, mesh and skin bytes, not just index names.
if($MeshDirectory -and $Bank -and $Mesh -and $Skin){
    $stamp=Join-Path $MeshDirectory 'cache-id.json'
    $identity=[ordered]@{bank=(Get-FileHash -LiteralPath $Bank).Hash;mesh=(Get-FileHash -LiteralPath $Mesh).Hash;skin=(Get-FileHash -LiteralPath $Skin).Hash}
    if(Test-Path -LiteralPath $stamp){
        $expected=Get-Content -LiteralPath $stamp -Raw -Encoding UTF8|ConvertFrom-Json
        if($expected.bank -ne $identity.bank -or $expected.mesh -ne $identity.mesh -or $expected.skin -ne $identity.skin){
            Write-Warning 'Cache de otra versión. Vista de esqueleto disponible; use una carpeta de caché nueva.'
            $MeshDirectory=$null
        }
    }elseif((Get-ChildItem -LiteralPath $MeshDirectory -Filter '*.meshpreview' -File | Measure-Object).Count -eq 0){
        [IO.File]::WriteAllText($stamp,($identity|ConvertTo-Json),[Text.UTF8Encoding]::new($false))
    }else{
        Write-Warning 'Cache sin identidad. No se mostrará una malla potencialmente desactualizada.'
        $MeshDirectory=$null
    }
}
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
     <Viewport3D Grid.Row="1" Name="MeshViewport" ClipToBounds="True" Visibility="Collapsed"/>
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
     <ComboBox Name="View" Width="95" SelectedIndex="0" Margin="0,0,14,0"><ComboBoxItem Content="Frente"/><ComboBoxItem Content="Lateral"/><ComboBoxItem Content="3/4"/></ComboBox>
     <CheckBox Name="MeshMode" Content="Malla 3D" Foreground="#E6F0F6" VerticalAlignment="Center" Margin="0,0,14,0"/>
     <CheckBox Name="Controls" Content="Controles IK" Foreground="#E6F0F6" VerticalAlignment="Center" Margin="0,0,14,0"/><TextBlock Name="Time" VerticalAlignment="Center" Foreground="#E6F0F6"/><Button Name="OpenGraph" Content="Grafo" Width="76" Margin="14,0,0,0" Background="#20364B" Foreground="#E6F0F6"/>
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
$graphButton=$window.FindName('OpenGraph')
$graphButton.IsEnabled=[bool]($GraphLauncher -and (Test-Path -LiteralPath $GraphLauncher))
$graphButton.Add_Click({if($GraphLauncher -and (Test-Path -LiteralPath $GraphLauncher)){Start-Process -FilePath $GraphLauncher}})
$script:Controls=$window.FindName('Controls')
$script:MeshMode=$window.FindName('MeshMode')
$script:Viewport=$window.FindName('MeshViewport')
$script:MeshCache=$null
$script:MeshEnabled=$false
$script:MeshMode.IsEnabled=[bool]$MeshDirectory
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
# Thin native WPF bridge: cache reader and mesh presentation only. Every pose
# and normal was already computed by the one Rust Skin/Director.
if($MeshDirectory){
$bridge=@"
using System;
using System.IO;
using System.Text;
using System.Collections.Generic;
using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Media3D;
public sealed class PlusDMeshCache : IDisposable {
    private readonly BinaryReader reader;
    private readonly long offset;
    private readonly int count;
    private readonly int[] groupIndex;
    private readonly int[] counts;
    private readonly MeshGeometry3D[] geometries;
    public int Frames {get; private set;}
    public readonly Model3DGroup Model=new Model3DGroup();
    public PlusDMeshCache(string path) {
        reader=new BinaryReader(File.Open(path,FileMode.Open,FileAccess.Read,FileShare.Read));
        try{
            if(Encoding.ASCII.GetString(reader.ReadBytes(8))!="PLSMPV01") throw new InvalidDataException("mesh signature");
            count=reader.ReadInt32();int ni=reader.ReadInt32();Frames=reader.ReadInt32();int fps=reader.ReadInt32();float dur=reader.ReadSingle();
            if(count<1||count>100000||ni<3||ni>300000||ni%3!=0||Frames<2||Frames>4096||fps<1||fps>120||dur<=0||float.IsInfinity(dur)||float.IsNaN(dur))
                throw new InvalidDataException("mesh dimensions");
            offset=28L+count*2L+ni*4L;
            if(reader.BaseStream.Length!=offset+Frames*count*24L || reader.BaseStream.Length>256L*1024*1024)
                throw new InvalidDataException("cache length");
            // Flat authored face colors; split once by material, not per frame.
            Dictionary<int,int> groups=new Dictionary<int,int>();
            List<int> colorList=new List<int>();List<int> sizeList=new List<int>();
            groupIndex=new int[count];int[] remap=new int[count];
            for(int i=0;i<count;i++){
                int color=reader.ReadUInt16();int g;
                if(!groups.TryGetValue(color,out g)){g=groups.Count;groups.Add(color,g);colorList.Add(color);sizeList.Add(0);}
                groupIndex[i]=g;remap[i]=sizeList[g];sizeList[g]++;
            }
            if(groups.Count>512)throw new InvalidDataException("preview material budget");
            counts=sizeList.ToArray();geometries=new MeshGeometry3D[counts.Length];
            Int32Collection[] indices=new Int32Collection[counts.Length];
            for(int g=0;g<counts.Length;g++)indices[g]=new Int32Collection();
            for(int i=0;i<ni;i+=3){
                int a=reader.ReadInt32(),b=reader.ReadInt32(),c=reader.ReadInt32();
                if(a<0||a>=count||b<0||b>=count||c<0||c>=count)throw new InvalidDataException("mesh index");
                int g=groupIndex[a];
                if(g!=groupIndex[b]||g!=groupIndex[c])throw new InvalidDataException("mixed face colors require a textured preview");
                indices[g].Add(remap[a]);indices[g].Add(remap[b]);indices[g].Add(remap[c]);
            }
            for(int g=0;g<counts.Length;g++){
                int c=colorList[g];
                var color=Color.FromRgb((byte)(((c>>11)&31)*255/31),(byte)(((c>>5)&63)*255/63),(byte)((c&31)*255/31));
                var brush=new SolidColorBrush(color);brush.Freeze();
                var mat=new DiffuseMaterial(brush);mat.Freeze();
                var geo=new MeshGeometry3D();indices[g].Freeze();geo.TriangleIndices=indices[g];geometries[g]=geo;
                var model=new GeometryModel3D(geo,mat);model.BackMaterial=mat;Model.Children.Add(model);
            }
        } catch {reader.Dispose();throw;}
    }
    public void Frame(int frame){
        if(frame<0||frame>=Frames)throw new ArgumentOutOfRangeException("frame");
        reader.BaseStream.Position=offset+(long)frame*count*24;
        Point3DCollection[] positions=new Point3DCollection[counts.Length];Vector3DCollection[] normals=new Vector3DCollection[counts.Length];
        for(int g=0;g<counts.Length;g++){positions[g]=new Point3DCollection(counts[g]);normals[g]=new Vector3DCollection(counts[g]);}
        for(int i=0;i<count;i++){
            double x=reader.ReadSingle(),y=reader.ReadSingle(),z=reader.ReadSingle(),nx=reader.ReadSingle(),ny=reader.ReadSingle(),nz=reader.ReadSingle();
            if(double.IsNaN(x)||double.IsInfinity(x)||double.IsNaN(y)||double.IsInfinity(y)||double.IsNaN(z)||double.IsInfinity(z)||
               double.IsNaN(nx)||double.IsInfinity(nx)||double.IsNaN(ny)||double.IsInfinity(ny)||double.IsNaN(nz)||double.IsInfinity(nz))
                throw new InvalidDataException("nonfinite cached pose");
            int g=groupIndex[i];positions[g].Add(new Point3D(x,y,z));normals[g].Add(new Vector3D(nx,ny,nz));
        }
        for(int g=0;g<counts.Length;g++){
            positions[g].Freeze();normals[g].Freeze();geometries[g].Positions=positions[g];geometries[g].Normals=normals[g];
        }
    }
    public void Dispose(){reader.Dispose();}
}
"@
$refs=@([Windows.Point].Assembly.Location,[Windows.Media.Media3D.MeshGeometry3D].Assembly.Location,[Windows.Window].Assembly.Location)
Add-Type -TypeDefinition $bridge -ReferencedAssemblies $refs
$script:Camera=[Windows.Media.Media3D.PerspectiveCamera]::new()
$Camera.FieldOfView=48
$Camera.UpDirection=[Windows.Media.Media3D.Vector3D]::new(0,1,0)
$Viewport.Camera=$Camera
$script:Group=[Windows.Media.Media3D.Model3DGroup]::new()
$ambient=[Windows.Media.Media3D.AmbientLight]::new([Windows.Media.Color]::FromRgb(135,135,145))
$directional=[Windows.Media.Media3D.DirectionalLight]::new([Windows.Media.Color]::FromRgb(230,230,220),[Windows.Media.Media3D.Vector3D]::new(-1,-1,1))
$Group.Children.Add($ambient);$Group.Children.Add($directional)
$script:Visual=[Windows.Media.Media3D.ModelVisual3D]::new();$Visual.Content=$Group;$Viewport.Children.Add($Visual)
}
function Set-MeshCamera {
    if(!$MeshDirectory){return}
    $pos=switch($View.SelectedIndex){
       1 { [Windows.Media.Media3D.Point3D]::new(4.6,1.15,0) }
       2 { [Windows.Media.Media3D.Point3D]::new(3.2,1.4,-3.4) }
       default { [Windows.Media.Media3D.Point3D]::new(0,1.12,-4.6) }
    }
    $Camera.Position=$pos;$Camera.LookDirection=[Windows.Media.Media3D.Vector3D]::new(-$pos.X,0.95-$pos.Y,-$pos.Z)
}
function Load-Mesh {
    if($MeshCache){$MeshCache.Dispose();$script:MeshCache=$null}
    if($MeshDirectory -and $Group.Children.Count -gt 2){$Group.Children.RemoveAt(2)}
    $script:MeshEnabled=$false
    if(!$MeshMode.IsChecked -or !$MeshDirectory){$Canvas.Visibility='Visible';$Viewport.Visibility='Collapsed';return}
    $cache=Join-Path $MeshDirectory ("clip-{0}.meshpreview" -f $Index)
    if(!(Test-Path -LiteralPath $cache) -and $MeshExporter -and $Bank -and $Mesh -and $Skin){
        # Cache on demand, bounded, never modify the source assets or engine.
        $used=[long](Get-ChildItem -LiteralPath $MeshDirectory -Filter '*.meshpreview' -File | Measure-Object Length -Sum).Sum
        $reader=[IO.BinaryReader]::new([IO.File]::OpenRead($Mesh))
        try {
            $sig=[Text.Encoding]::ASCII.GetString($reader.ReadBytes(4));$nv=$reader.ReadUInt32();$ni=$reader.ReadUInt32()
        } finally { $reader.Dispose() }
        $estimate=28L+2L*$nv+4L*$ni+$Data.clips[$Index].frames.Count*([long]$nv)*24
        if($sig -in @('ASH1','ASH2') -and $nv -gt 0 -and $nv -le 100000 -and $ni -le 300000 -and $used+$estimate -le 512MB -and $estimate -le 256MB){
            $Current.Text='Preparando malla en Rust...';$Root.UpdateLayout()
            $tmp=$cache+'.'+[guid]::NewGuid().ToString('N')+'.partial'
            & $MeshExporter $Bank $Mesh $Skin $Data.clips[$Index].name $tmp | Out-Null
            if($LASTEXITCODE -eq 0 -and (Test-Path -LiteralPath $tmp)){Move-Item -LiteralPath $tmp -Destination $cache}
            elseif(Test-Path -LiteralPath $tmp){Remove-Item -LiteralPath $tmp}
            $Current.Text=$Data.clips[$Index].name
        }
    }
    if(Test-Path -LiteralPath $cache){
        try{
            $script:MeshCache=[PlusDMeshCache]::new($cache)
            if($MeshCache.Frames -ne $Data.clips[$Index].frames.Count){throw 'Frame count mismatch'}
            $Group.Children.Add($MeshCache.Model)
            $script:MeshEnabled=$true
        }catch{
            if($MeshCache){$MeshCache.Dispose();$script:MeshCache=$null}
            $Seam.Text='No se pudo abrir la malla; se conserva el esqueleto.'
        }
    }
    $Canvas.Visibility=if($MeshEnabled){'Collapsed'}else{'Visible'}
    $Viewport.Visibility=if($MeshEnabled){'Visible'}else{'Collapsed'}
    Set-MeshCamera
}
function Draw-Pose {
    $clip0=$Data.clips[$Index];$frame=[int][Math]::Round($Timeline.Value);$frame=[Math]::Min($clip0.frames.Count-1,[Math]::Max(0,$frame))
    if($MeshEnabled -and $MeshCache){
        $MeshCache.Frame($frame)
        Set-MeshCamera
        $Time.Text=("Frame {0}/{1}  |  {2:F2}/{3:F2} s" -f $frame,($clip0.frames.Count-1),($frame/$Data.fps),$clip0.duration)
        return
    }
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
    $script:MeshEnabled=$false
    $Timeline.Maximum=$c.frames.Count-1;$Timeline.Value=0
    Load-Mesh;Draw-Pose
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
$MeshMode.Add_Checked({Load-Mesh;Draw-Pose});$MeshMode.Add_Unchecked({Load-Mesh;Draw-Pose})
$List.Add_SelectionChanged({Select-Clip})
foreach($c in $Data.clips){$List.Items.Add($c.name)|Out-Null}
$selected=0
if($Clip){for($i=0;$i -lt $Data.clips.Count;$i++){if($Data.clips[$i].name -ceq $Clip){$selected=$i;break}}}
$List.SelectedIndex=$selected
$List.ScrollIntoView($List.SelectedItem)
if($StartMesh -and $MeshDirectory){$MeshMode.IsChecked=$true}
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
    $window.Add_Closed({$Timer.Stop();if($MeshCache){$MeshCache.Dispose()}});$window.ShowDialog()|Out-Null
}