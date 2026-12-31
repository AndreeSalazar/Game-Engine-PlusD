# Native authoring GUI. Edits only a graph recipe; Rust validates and evaluates it.
param(
    [Parameter(Mandatory=$true)][string]$Recipe,
    [Parameter(Mandatory=$true)][string]$Manifest,
    [Parameter(Mandatory=$true)][string]$Bank,
    [Parameter(Mandatory=$true)][string]$Validator,
    [string]$Capture, [string]$BlendCapture,
    [switch]$SelfTest
)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName PresentationCore,PresentationFramework,WindowsBase
$script:RecipePath=(Get-Item -LiteralPath $Recipe).FullName
$script:Baseline=(Get-FileHash -LiteralPath $RecipePath).Hash
$script:Data=Get-Content -LiteralPath $RecipePath -Raw -Encoding UTF8|ConvertFrom-Json
$meta=Get-Content -LiteralPath $Manifest -Raw -Encoding UTF8|ConvertFrom-Json
if($Data.version -ne 1 -or $Data.states.Count -gt 128 -or $Data.edges.Count -gt 4096){throw 'Grafico incompatible'}
$xaml=@"
<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" Title="PlusD Animation | Editor de grafo" Width="1230" Height="780" MinWidth="960" MinHeight="650" WindowStartupLocation="CenterScreen" Background="#101722" Foreground="#E6F0F6">
 <Grid Name="Root" Margin="16" Background="#101722">
  <Grid.RowDefinitions><RowDefinition Height="58"/><RowDefinition Height="*"/><RowDefinition Height="58"/></Grid.RowDefinitions>
  <StackPanel><TextBlock Text="PlusD  /  ANIMATION GRAPH" FontSize="25" Foreground="#53DDEB" FontWeight="SemiBold"/><TextBlock Name="Subtitle" Foreground="#9CB4CC" Text="Estados declarativos | transiciones validadas por Rust"/></StackPanel>
  <Grid Grid.Row="1">
   <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="350"/></Grid.ColumnDefinitions>
   <Border Background="#0B111C" BorderBrush="#2A4157" BorderThickness="1" CornerRadius="8" Margin="0,0,10,0">
    <Canvas Name="Graph" ClipToBounds="True" Background="#0B111C"/>
   </Border>
   <Border Grid.Column="1" Background="#172334" BorderBrush="#2A4157" BorderThickness="1" CornerRadius="8" Padding="12">
    <ScrollViewer VerticalScrollBarVisibility="Auto"><StackPanel>
     <TextBlock Text="ESTADO" Foreground="#53DDEB" FontWeight="Bold"/>
     <ComboBox Name="StateList" Margin="0,5,0,8"/>
     <Label Content="Nombre" Foreground="#9CB4CC"/><TextBox Name="StateName"/>
     <Label Content="Clip Blender" Foreground="#9CB4CC"/><ComboBox Name="StateClip"/>
     <UniformGrid Columns="2" Margin="0,6,0,0">
      <StackPanel Margin="0,0,5,0"><TextBlock Text="Modo" Foreground="#9CB4CC"/><ComboBox Name="StateMode"><ComboBoxItem Content="loop"/><ComboBoxItem Content="once"/></ComboBox></StackPanel>
      <StackPanel><TextBlock Text="Ritmo" Foreground="#9CB4CC"/><TextBox Name="StateRate"/></StackPanel>
      <StackPanel Margin="0,6,5,0"><TextBlock Text="Fundido (s)" Foreground="#9CB4CC"/><TextBox Name="StateFade"/></StackPanel>
      <StackPanel Margin="0,6,0,0"><TextBlock Text="Fase" Foreground="#9CB4CC"/><ComboBox Name="StatePhase"><ComboBoxItem Content="restart"/><ComboBoxItem Content="preserve"/></ComboBox></StackPanel>
     </UniformGrid>
     <Label Content="Interpolacion del clip" Foreground="#9CB4CC"/><ComboBox Name="StateInterpolation"><ComboBoxItem Content="step"/><ComboBoxItem Content="linear"/></ComboBox>
     <UniformGrid Columns="2" Margin="0,6,0,0"><StackPanel Margin="0,0,5,0"><TextBlock Text="Contacto A (fase)" Foreground="#9CB4CC"/><TextBox Name="MarkerOne"/></StackPanel><StackPanel><TextBlock Text="Contacto B (fase)" Foreground="#9CB4CC"/><TextBox Name="MarkerTwo"/></StackPanel></UniformGrid>
     <Label Content="Variantes de ciclo (un clip por linea)" Foreground="#9CB4CC"/><TextBox Name="StateVariants" AcceptsReturn="True" MinHeight="42" VerticalScrollBarVisibility="Auto"/>
     <Label Content="Cambiar cada N ciclos" Foreground="#9CB4CC"/><TextBox Name="VariantCycles" Text="1"/>
     <UniformGrid Columns="2" Margin="0,9,0,5"><Button Name="ApplyState" Content="Aplicar estado" Margin="0,0,4,4"/><Button Name="AddState" Content="Nuevo estado" Margin="0,0,0,4"/><Button Name="RemoveState" Content="Quitar estado" Margin="0,0,4,0"/><Button Name="Initial" Content="Estado inicial"/></UniformGrid>
     <Separator Margin="0,8"/>
     <TextBlock Text="TRANSICIÓN" Foreground="#53DDEB" FontWeight="Bold"/>
     <Label Content="Desde" Foreground="#9CB4CC"/><ComboBox Name="From"/>
     <Label Content="Hasta" Foreground="#9CB4CC"/><ComboBox Name="To"/>
     <UniformGrid Columns="2" Margin="0,6,0,0">
      <StackPanel Margin="0,0,5,0"><TextBlock Text="Fundido (s)" Foreground="#9CB4CC"/><TextBox Name="EdgeFade" Text="0.15"/></StackPanel>
      <StackPanel><TextBlock Text="Fase" Foreground="#9CB4CC"/><ComboBox Name="EdgePhase" SelectedIndex="1"><ComboBoxItem Content="restart"/><ComboBoxItem Content="preserve"/></ComboBox></StackPanel>
     </UniformGrid>
     <UniformGrid Columns="2" Margin="0,9,0,0"><Button Name="ApplyEdge" Content="Añadir / ajustar" Margin="0,0,4,0"/><Button Name="RemoveEdge" Content="Quitar conexión"/></UniformGrid>
     <Button Name="PreviewBlend" Content="Vista previa de fundido y contactos" Margin="0,8,0,0"/>
     <TextBlock Margin="0,10,0,0" Text="Los cambios quedan en la receta privada; no se aplican a la partida." TextWrapping="Wrap" Foreground="#9CB4CC"/>
    </StackPanel></ScrollViewer>
   </Border>
  </Grid>
  <Border Grid.Row="2" Background="#172334" BorderBrush="#2A4157" BorderThickness="1" CornerRadius="8" Margin="0,10,0,0" Padding="10">
   <DockPanel><StackPanel DockPanel.Dock="Right" Orientation="Horizontal"><Button Name="Validate" Content="Validar en Rust" Width="130" Margin="0,0,8,0"/><Button Name="Save" Content="Guardar receta" Width="130" Background="#53DDEB" Foreground="#14212B" FontWeight="Bold"/></StackPanel><TextBlock Name="Status" Text="Sin guardar" VerticalAlignment="Center" TextWrapping="Wrap" Foreground="#BDD4E7"/></DockPanel>
  </Border>
 </Grid>
</Window>
"@
$window=[Windows.Markup.XamlReader]::Parse($xaml)
$script:Root=$window.FindName('Root')
$script:Canvas=$window.FindName('Graph')
$script:StateList=$window.FindName('StateList')
$script:StateName=$window.FindName('StateName')
$script:StateClip=$window.FindName('StateClip')
$script:StateMode=$window.FindName('StateMode')
$script:StateRate=$window.FindName('StateRate')
$script:StateFade=$window.FindName('StateFade')
$script:StatePhase=$window.FindName('StatePhase')
$script:StateInterpolation=$window.FindName('StateInterpolation')
$script:MarkerOne=$window.FindName('MarkerOne')
$script:MarkerTwo=$window.FindName('MarkerTwo')
$script:StateVariants=$window.FindName('StateVariants')
$script:VariantCycles=$window.FindName('VariantCycles')
$script:From=$window.FindName('From')
$script:To=$window.FindName('To')
$script:EdgeFade=$window.FindName('EdgeFade')
$script:EdgePhase=$window.FindName('EdgePhase')
$script:Status=$window.FindName('Status')
$script:Subtitle=$window.FindName('Subtitle')
$script:Busy=$false
$script:Dirty=$false
$script:Culture=[Globalization.CultureInfo]::InvariantCulture
$cyan=[Windows.Media.SolidColorBrush]::new([Windows.Media.ColorConverter]::ConvertFromString('#53DDEB'))
$slate=[Windows.Media.SolidColorBrush]::new([Windows.Media.ColorConverter]::ConvertFromString('#496278'))
$gold=[Windows.Media.SolidColorBrush]::new([Windows.Media.ColorConverter]::ConvertFromString('#F5BF68'))
$nodebg=[Windows.Media.SolidColorBrush]::new([Windows.Media.ColorConverter]::ConvertFromString('#20364B'))
$white=[Windows.Media.SolidColorBrush]::new([Windows.Media.ColorConverter]::ConvertFromString('#E6F0F6'))
function Number([string]$value,[double]$lo,[double]$hi){
    $v=0.0
    if(-not [double]::TryParse($value,[Globalization.NumberStyles]::Float,$Culture,[ref]$v) -or [double]::IsNaN($v) -or [double]::IsInfinity($v) -or $v -lt $lo -or $v -gt $hi){throw "Valor fuera de rango: $lo..$hi"}
    return $v
}
function Selected-Value($combo){if($combo.SelectedItem -is [Windows.Controls.ComboBoxItem]){return [string]$combo.SelectedItem.Content};return [string]$combo.SelectedItem}
function Pick-Combo($combo,[string]$value){
    for($i=0;$i -lt $combo.Items.Count;$i++){
        $item=$combo.Items[$i];$text=if($item -is [Windows.Controls.ComboBoxItem]){[string]$item.Content}else{[string]$item}
        if($text -ceq $value){$combo.SelectedIndex=$i;return}
    }
    $combo.SelectedIndex=-1
}
function Draw-Graph{
    if($Busy){return}
    $Canvas.Children.Clear();$w=$Canvas.ActualWidth;$h=$Canvas.ActualHeight
    if($w -lt 100 -or $h -lt 100){return}
    $Subtitle.Text="$($Data.states.Count) estados | $($Data.edges.Count) conexiones | inicial: $($Data.initial) | receta editable, no activa en juego"
    $positions=@{};$others=@($Data.states|Where-Object {$_.name -cne $Data.initial})
    $positions[$Data.initial]=@(($w/2),($h/2))
    for($i=0;$i -lt $others.Count;$i++){
        $angle=-[Math]::PI/2+2*[Math]::PI*$i/[Math]::Max(1,$others.Count)
        $positions[$others[$i].name]=@(($w/2+($w/2-85)*[Math]::Cos($angle)),($h/2+($h/2-44)*[Math]::Sin($angle)))
    }
    # Directed edges are shown as offset pairs; selecting an edge highlights it.
    foreach($e in $Data.edges){
        if(!$positions.ContainsKey($e.from) -or !$positions.ContainsKey($e.to)){continue}
        $a=$positions[$e.from];$b=$positions[$e.to]
        $dx=$b[0]-$a[0];$dy=$b[1]-$a[1];$length=[Math]::Sqrt($dx*$dx+$dy*$dy)
        if($length -lt 1){continue}
        $ux=$dx/$length;$uy=$dy/$length
        $inset=[Math]::Min([Math]::Min(69/[Math]::Max(0.0001,[Math]::Abs($ux)),21/[Math]::Max(0.0001,[Math]::Abs($uy)))+3,$length*0.40)
        $x1=$a[0]+$ux*$inset-$uy*4;$y1=$a[1]+$uy*$inset+$ux*4
        $x2=$b[0]-$ux*$inset-$uy*4;$y2=$b[1]-$uy*$inset+$ux*4
        $selected=$e.from -ceq [string]$From.SelectedItem -and $e.to -ceq [string]$To.SelectedItem
        $brush=if($selected){$gold}else{$slate}
        $line=[Windows.Shapes.Line]::new();$line.X1=$x1;$line.Y1=$y1;$line.X2=$x2;$line.Y2=$y2;$line.Stroke=$brush;$line.StrokeThickness=if($selected){2.6}else{1.1}
        $Canvas.Children.Add($line)|Out-Null
        $arrow=[Windows.Shapes.Polygon]::new();$arrow.Fill=$brush
        $pts=[Windows.Media.PointCollection]::new()
        $pts.Add([Windows.Point]::new($x2,$y2));$pts.Add([Windows.Point]::new($x2-8*$ux-4*$uy,$y2-8*$uy+4*$ux));$pts.Add([Windows.Point]::new($x2-8*$ux+4*$uy,$y2-8*$uy-4*$ux))
        $arrow.Points=$pts;$Canvas.Children.Add($arrow)|Out-Null
    }
    foreach($st in $Data.states){
        $v=$positions[$st.name];if(!$v){continue}
        $node=[Windows.Controls.Button]::new();$node.Width=138;$node.Height=42;$node.Tag=$st.name;$node.Content=$st.name
        $node.Background=$nodebg;$node.Foreground=$white;$node.BorderThickness=[Windows.Thickness]::new(1.5)
        $node.BorderBrush=if($st.name -ceq $Data.initial){$gold}elseif($st.name -ceq [string]$StateList.SelectedItem){$cyan}else{$slate}
        $node.ToolTip=$st.clip;$node.Add_Click({param($sender,$eventArgs);Pick-Combo $StateList ([string]$sender.Tag)})
        [Windows.Controls.Canvas]::SetLeft($node,$v[0]-69);[Windows.Controls.Canvas]::SetTop($node,$v[1]-21);$Canvas.Children.Add($node)|Out-Null
    }
}
function Load-State{
    if($Busy -or $StateList.SelectedIndex -lt 0){return}
    $st=$Data.states[$StateList.SelectedIndex]
    $StateName.Text=$st.name;Pick-Combo $StateClip $st.clip;Pick-Combo $StateMode $st.playback;Pick-Combo $StatePhase $st.phase
    $StateRate.Text=([double]$st.rate).ToString($Culture);$StateFade.Text=([double]$st.fade).ToString($Culture)
    Pick-Combo $StateInterpolation ($(if($st.interpolation){$st.interpolation}else{'step'}))
    $MarkerOne.Text=if($st.markers){([double]$st.markers[0]).ToString($Culture)}else{''}
    $MarkerTwo.Text=if($st.markers){([double]$st.markers[1]).ToString($Culture)}else{''}
    $StateVariants.Text=(@($st.variants)|Where-Object {$_}) -join "`r`n"
    $VariantCycles.Text=if($st.variation_cycles){[string]$st.variation_cycles}else{'1'};Draw-Graph
}
function Load-Edge{
    if($Busy){return}
    $existing=@($Data.edges|Where-Object {$_.from -ceq [string]$From.SelectedItem -and $_.to -ceq [string]$To.SelectedItem})
    if($existing.Count -eq 1){$EdgeFade.Text=([double]$existing[0].fade).ToString($Culture);Pick-Combo $EdgePhase $existing[0].phase}
    Draw-Graph
}
function Refresh-Lists([string]$selected){
    $script:Busy=$true
    $f=[string]$From.SelectedItem;$t=[string]$To.SelectedItem
    $StateList.Items.Clear();$From.Items.Clear();$To.Items.Clear()
    foreach($st in $Data.states){$StateList.Items.Add($st.name)|Out-Null;$From.Items.Add($st.name)|Out-Null;$To.Items.Add($st.name)|Out-Null}
    Pick-Combo $StateList $selected;if($StateList.SelectedIndex -lt 0){$StateList.SelectedIndex=0}
    Pick-Combo $From $f;if($From.SelectedIndex -lt 0){$From.SelectedIndex=0}
    Pick-Combo $To $t;if($To.SelectedIndex -lt 0){$To.SelectedIndex=[Math]::Min(1,$To.Items.Count-1)}
    $script:Busy=$false;Load-State;Load-Edge
}
function Make-State{
    $name=$StateName.Text.Trim();$clip=Selected-Value $StateClip;$mode=Selected-Value $StateMode;$phase=Selected-Value $StatePhase
    if(!$name -or !$clip -or $mode -notin @('loop','once') -or $phase -notin @('restart','preserve')){throw 'Estado incompleto'}
    $result=[pscustomobject]@{name=$name;clip=$clip;playback=$mode;rate=(Number $StateRate.Text 0.05 4);fade=(Number $StateFade.Text 0 10);phase=$phase}
    $interpolation=Selected-Value $StateInterpolation
    if($interpolation -notin @('step','linear')){throw 'Selecciona interpolacion'}
    $result|Add-Member -NotePropertyName interpolation -NotePropertyValue $interpolation
    if($MarkerOne.Text -or $MarkerTwo.Text){
        if($mode -ne 'loop' -or !$MarkerOne.Text -or !$MarkerTwo.Text){throw 'Los dos contactos requieren un estado en loop'}
        $result|Add-Member -NotePropertyName markers -NotePropertyValue @((Number $MarkerOne.Text 0 .999999),(Number $MarkerTwo.Text 0 .999999))
    }
    $variants=@($StateVariants.Text -split '\r?\n' | ForEach-Object {$_.Trim()} | Where-Object {$_})
    if($variants.Count){
        if($mode -ne 'loop'){throw 'Variantes requieren modo loop'}
        $cycles=Number $VariantCycles.Text 1 1000
        if($cycles -ne [Math]::Floor($cycles)){throw 'Ciclos debe ser entero'}
        $result|Add-Member -NotePropertyName variants -NotePropertyValue $variants
        $result|Add-Member -NotePropertyName variation_cycles -NotePropertyValue ([int]$cycles)
    }
    $result
}
function Mark-Dirty {$script:Dirty=$true;$Status.Text='Cambios sin guardar: validar antes de activar.';Draw-Graph}
function Check-Recipe([bool]$save){
    $candidate=$RecipePath+'.'+[guid]::NewGuid().ToString('N')+'.tmp'
    try{
        [IO.File]::WriteAllText($candidate,($Data|ConvertTo-Json -Depth 16),[Text.UTF8Encoding]::new($false))
        $previousPreference=$ErrorActionPreference;try{$ErrorActionPreference="Continue";$output=& $Validator $Bank $candidate 2>&1;$exit=$LASTEXITCODE}finally{$ErrorActionPreference=$previousPreference}
        if($exit -ne 0){$Status.Text='NO VÁLIDO: '+($output -join ' ');return}
        $Status.Text=$output -join ' '
        if($save){
            if((Get-FileHash -LiteralPath $RecipePath).Hash -ne $Baseline){throw 'Otro proceso cambió la receta. Reabre antes de guardar.'}
            $backup=$RecipePath+'.bak-'+[DateTime]::Now.ToString('yyyyMMdd-HHmmssfff')
            [IO.File]::Replace($candidate,$RecipePath,$backup);$script:Baseline=(Get-FileHash -LiteralPath $RecipePath).Hash;$script:Dirty=$false
            $Status.Text+=' | Guardado con respaldo'
        }
    }catch{$Status.Text=$_.Exception.Message}finally{
        if(Test-Path -LiteralPath $candidate){Remove-Item -LiteralPath $candidate}
    }
}
foreach($c in $meta.clips){$StateClip.Items.Add($c.name)|Out-Null}
$StateList.Add_SelectionChanged({Load-State})
$From.Add_SelectionChanged({Load-Edge});$To.Add_SelectionChanged({Load-Edge})
$Canvas.Add_SizeChanged({Draw-Graph})
$window.FindName('ApplyState').Add_Click({
    try{
        if($StateList.SelectedIndex -lt 0){throw 'Selecciona estado'}
        $old=$Data.states[$StateList.SelectedIndex];$new=Make-State
        if($new.name -cne $old.name -and @($Data.states|Where-Object {$_.name -ceq $new.name}).Count){throw 'Nombre duplicado'}

        foreach($e in $Data.edges){if($e.from -ceq $old.name){$e.from=$new.name};if($e.to -ceq $old.name){$e.to=$new.name}}
        if($Data.initial -ceq $old.name){$Data.initial=$new.name}
        $Data.states[$StateList.SelectedIndex]=$new;Refresh-Lists $new.name;Mark-Dirty
    }catch{$Status.Text=$_.Exception.Message}
})
$window.FindName('AddState').Add_Click({
    try{$new=Make-State;if(@($Data.states|Where-Object {$_.name -ceq $new.name}).Count){throw 'Escribe un nombre nuevo'};$Data.states=@($Data.states)+$new;Refresh-Lists $new.name;Mark-Dirty}catch{$Status.Text=$_.Exception.Message}
})
$window.FindName('RemoveState').Add_Click({
    if($StateList.SelectedIndex -lt 0){return}
    $name=[string]$StateList.SelectedItem
    if($name -ceq $Data.initial){$Status.Text='Selecciona otro inicial antes de quitar este estado';return}
    $Data.states=@($Data.states|Where-Object {$_.name -cne $name});$Data.edges=@($Data.edges|Where-Object {$_.from -cne $name -and $_.to -cne $name})
    Refresh-Lists $Data.initial;Mark-Dirty
})
$window.FindName('Initial').Add_Click({if($StateList.SelectedIndex -ge 0){$Data.initial=[string]$StateList.SelectedItem;Mark-Dirty}})
$window.FindName('ApplyEdge').Add_Click({
    try{
        $f=[string]$From.SelectedItem;$t=[string]$To.SelectedItem
        if(!$f -or !$t -or $f -ceq $t){throw 'Desde y hasta deben ser distintos'}
        $edge=[pscustomobject]@{from=$f;to=$t;fade=(Number $EdgeFade.Text 0 10);phase=(Selected-Value $EdgePhase)}
        $Data.edges=@($Data.edges|Where-Object {$_.from -cne $f -or $_.to -cne $t})+$edge;Mark-Dirty
    }catch{$Status.Text=$_.Exception.Message}
})
$window.FindName('RemoveEdge').Add_Click({
    $f=[string]$From.SelectedItem;$t=[string]$To.SelectedItem
    $Data.edges=@($Data.edges|Where-Object {$_.from -cne $f -or $_.to -cne $t});Mark-Dirty
})
$window.FindName('PreviewBlend').Add_Click({
    $candidate=$RecipePath+'.'+[guid]::NewGuid().ToString('N')+'.preview.json'
    try {
        $f=[string]$From.SelectedItem;$t=[string]$To.SelectedItem
        if(!$f -or !$t -or $f -ceq $t){throw 'Selecciona una transicion'}
        $previewExe=Join-Path (Split-Path -Parent $Validator) 'director_blend_preview.exe'
        if(!(Test-Path -LiteralPath $previewExe)){throw 'Falta compilar director_blend_preview'}
        [IO.File]::WriteAllText($candidate,($Data|ConvertTo-Json -Depth 18),[Text.UTF8Encoding]::new($false))
        $extra=@{};if($BlendCapture){$extra.Capture=$BlendCapture}
        & (Join-Path $PSScriptRoot 'DirectorBlendPreview.ps1') -Bank $Bank -Recipe $candidate -Manifest $Manifest -Evaluator $previewExe -From $f -To $t @extra
    }catch{$Status.Text=$_.Exception.Message}finally{if(Test-Path -LiteralPath $candidate){Remove-Item -LiteralPath $candidate}}
})
$window.FindName('Validate').Add_Click({Check-Recipe $false})
$window.FindName('Save').Add_Click({Check-Recipe $true})
Refresh-Lists $Data.initial
if($Capture){
    $Root.Measure([Windows.Size]::new(1198,730));$Root.Arrange([Windows.Rect]::new(0,0,1198,730));$Root.UpdateLayout()
    Pick-Combo $From 'Idle';Pick-Combo $To 'Walk'
    if($SelfTest){
        $before=(Get-FileHash -LiteralPath $RecipePath).Hash
        $StateName.Text='Test unreachable';$window.FindName('AddState').RaiseEvent([Windows.RoutedEventArgs]::new([Windows.Controls.Button]::ClickEvent))
        if($Data.states.Count -ne 9){throw "Add state test failed: $($Status.Text)"}
        Check-Recipe $false
        if(-not $Status.Text.StartsWith('NO VÁLIDO')){throw "Unreachable state unexpectedly valid: $($Status.Text)"}
        if((Get-FileHash -LiteralPath $RecipePath).Hash -ne $before){throw 'Invalid edit modified recipe'}
        $window.FindName('RemoveState').RaiseEvent([Windows.RoutedEventArgs]::new([Windows.Controls.Button]::ClickEvent))
        Pick-Combo $From 'Idle';Pick-Combo $To 'Walk';$EdgeFade.Text='0.22'
        $window.FindName('ApplyEdge').RaiseEvent([Windows.RoutedEventArgs]::new([Windows.Controls.Button]::ClickEvent))
        Check-Recipe $true
        if(-not $Status.Text.Contains('Guardado con respaldo')){throw 'Save test failed'}
        $after=Get-Content -LiteralPath $RecipePath -Raw -Encoding UTF8|ConvertFrom-Json
        $edge=@($after.edges|Where-Object {$_.from -eq 'Idle' -and $_.to -eq 'Walk'})[0]
        if($edge.fade -ne 0.22 -or (Get-FileHash -LiteralPath $RecipePath).Hash -eq $before){throw 'Save not verified'}
        if($BlendCapture){$window.FindName('PreviewBlend').RaiseEvent([Windows.RoutedEventArgs]::new([Windows.Controls.Button]::ClickEvent));if(!(Test-Path -LiteralPath $BlendCapture)){throw 'Blend preview did not render'}}
    }else{Check-Recipe $false}
    Draw-Graph;$Root.UpdateLayout()
    $bitmap=[Windows.Media.Imaging.RenderTargetBitmap]::new(1198,730,96,96,[Windows.Media.PixelFormats]::Pbgra32);$bitmap.Render($Root)
    $encoder=[Windows.Media.Imaging.PngBitmapEncoder]::new();$encoder.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($bitmap))
    $stream=[IO.File]::Open($Capture,[IO.FileMode]::CreateNew);try{$encoder.Save($stream)}finally{$stream.Dispose()}
    Write-Output $Status.Text
}else{
    $window.Add_Closing({param($sender,$e);if($Dirty){
        $answer=[Windows.MessageBox]::Show('Descartar cambios no guardados?','PlusD Graph','YesNo','Warning')
        if($answer -ne 'Yes'){$e.Cancel=$true}
    }})
    $window.ShowDialog()|Out-Null
}