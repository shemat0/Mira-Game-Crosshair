using System;
using System.IO;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Runtime.InteropServices;
using System.Xml.Serialization;
using F=System.Windows.Forms;
using System.Windows.Threading;
using System.Reflection;
 public class Entry {
 public string Name;
 public Config Style;
 }
 public class Library {
 public System.Collections.Generic.List<Entry> Items=new System.Collections.Generic.List<Entry>();
 }
 public class CanvasPrefs {
 public int Width=65,Height=65,Zoom=1,Background=0;
 public bool Grid=false,Axes=true,Huge=false;
 public CanvasPrefs Copy(){return (CanvasPrefs)MemberwiseClone();}
 }
public class Config {
 public bool English;
 public CanvasPrefs Canvas=new CanvasPrefs();
 public Config Copy(){var copy=(Config)MemberwiseClone();copy.Canvas=Canvas.Copy();return copy;}
 public int Length=10,Gap=4,Width=2,Angle=0,Diameter=4,Radius=14,Rim=2,Alpha=100,Outline=1,Monitor=0,Background=0,Zoom=4;
 public bool Lines=true,Dot=false,Ring=false,Round=false,Top=true,Visible=true;
 public string Color="#5EF2BA";
 public int Mode,X,Y,Vertical=10,InnerAlpha=100,OuterAlpha=75,OuterLength=6,OuterVertical=6,OuterWidth=2,OuterGap=20,OuterAngle=0,DotAlpha=100,RingAlpha=100,EdgeAlpha=100,ArtSize=64,ArtAngle;
 public bool Outer=true,OuterTop=true,OuterRound,Square,Split,OuterSplit;
 public string OuterColor="#FFFFFF",EdgeColor="#000000",Drawing,Picture;
 public double Scale=100;
 // Longest side of the drawn bounds in screen pixels at the original 1:1 scale.
 public double BaseSize(){
 bool advanced=Mode==1;
 double border=advanced&&EdgeAlpha==0?0:Outline;
 double radius=Math.Max(Ring&&(!advanced||RingAlpha>0)?Radius+Rim*.5+border:0,
                        Dot&&(!advanced||DotAlpha>0)?Diameter*.5+border:0);
 Rect bounds=new Rect(-radius,-radius,2*radius,2*radius);
 if(Lines&&(!advanced||InnerAlpha>0))
 IncludeArms(ref bounds,Angle,Top,Round,Width,Gap,Length,advanced&&Split?Vertical:Length,border);
 if(advanced&&Outer&&OuterAlpha>0)
 IncludeArms(ref bounds,OuterAngle,OuterTop,OuterRound,OuterWidth,OuterGap,OuterLength,OuterSplit?OuterVertical:OuterLength,border);
 return Math.Max(bounds.Width,bounds.Height);
 }
 static void IncludeArms(ref Rect bounds,int angle,bool top,bool round,int width,int gap,int length,int vertical,double outline){
 for(int i=0;i<(top?4:3);i++){
 double theta=(angle+i*90)*Math.PI/180;
 double cos=Math.Cos(theta),sin=Math.Sin(theta);
 double halfLength=(i%2==0?length:vertical)*.5;
 double mid=gap+halfLength,x=mid*cos,y=mid*sin;
 double a=halfLength+outline,b=width*.5+outline;
 // WPF clamps the corner radius independently along each axis.
 double rx=round?Math.Min(a,b):0,ry=round?b:0;
 double dx=Math.Abs(cos)*(a-rx)+Math.Abs(sin)*(b-ry)+Math.Sqrt(rx*rx*cos*cos+ry*ry*sin*sin);
 double dy=Math.Abs(sin)*(a-rx)+Math.Abs(cos)*(b-ry)+Math.Sqrt(rx*rx*sin*sin+ry*ry*cos*cos);
 bounds.Union(new Rect(x-dx,y-dy,2*dx,2*dy));
 }}
 public int Mods=3,Vk=72;
}
class Sight:FrameworkElement {
 public Config c; public bool grid; public double zoom;
 public static Brush B(string s){return new SolidColorBrush((Color)ColorConverter.ConvertFromString(s));}
 protected override void OnRender(DrawingContext d){
 double x=ActualWidth/2,y=ActualHeight/2;
 if(grid && c.Background==0){
 Pen p=new Pen(B("#203D5760"),1);
 for(int i=-7;i<=7;i++){d.DrawLine(p,new Point(x+i*24,1),new Point(x+i*24,y*2-1));d.DrawLine(p,new Point(1,y+i*24),new Point(x*2-1,y+i*24));}
 foreach(int r in new[]{74,114}) d.DrawEllipse(null,p,new Point(x,y),r,r);
 }
 d.PushTransform(new TranslateTransform(x,y));
 d.PushOpacity(c.Alpha/100.0);
 if(c.Mode>=2){
 string data=c.Mode==2?c.Drawing:c.Picture;
 if(data!=cache){cache=data;cached=Decode(data);}
 var bitmap=c.Mode==2?(Live??cached):cached;
 if(bitmap!=null){
 double scale=zoom*c.ArtSize/Math.Max(bitmap.PixelWidth,bitmap.PixelHeight);
 double width=bitmap.PixelWidth*scale,height=bitmap.PixelHeight*scale;
 d.PushTransform(new RotateTransform(c.Mode==3?c.ArtAngle:0));
 d.DrawImage(bitmap,new Rect(-width/2,-height/2,width,height));d.Pop();}
 }else{
 double k=zoom*c.Scale/100.0;
 d.PushTransform(new ScaleTransform(k,k));
 bool adv=c.Mode==1;
 for(int i=c.Outline>0?1:0;i>=0;i--){
 double o=i*c.Outline;
 Brush b=i==1?B(adv?c.EdgeColor:"#000000"):B(c.Color);
 d.PushOpacity(adv&&i==1?c.EdgeAlpha/100.0:1);
 if(c.Ring){
 d.PushOpacity(adv?c.RingAlpha/100.0:1);
 double half=c.Rim/2.0+o;if(half>=c.Radius)d.DrawEllipse(b,null,new Point(),c.Radius+half,c.Radius+half);else d.DrawEllipse(null,new Pen(b,2*half),new Point(),c.Radius,c.Radius);
 d.Pop();}
 if(adv&&c.Outer)Arms(d,i==1?b:B(c.OuterColor),o,c.OuterAngle,c.OuterTop,c.OuterRound,c.OuterWidth,c.OuterGap,c.OuterLength,c.OuterSplit?c.OuterVertical:c.OuterLength,c.OuterAlpha);
 if(c.Lines)Arms(d,b,o,c.Angle,c.Top,c.Round,c.Width,c.Gap,c.Length,adv&&c.Split?c.Vertical:c.Length,adv?c.InnerAlpha:100);
 if(c.Dot){
 d.PushOpacity(adv?c.DotAlpha/100.0:1);
 double r=c.Diameter/2.0+o;
 if(adv&&c.Square)d.DrawRectangle(b,null,new Rect(-r,-r,r*2,r*2));else d.DrawEllipse(b,null,new Point(),r,r);
 d.Pop();}
 d.Pop();
 }
 d.Pop();}
 d.Pop();d.Pop();
 }
 string cache; BitmapSource cached; public BitmapSource Live;
 static void Arms(DrawingContext d,Brush b,double o,int angle,bool top,bool round,int width,int gap,int length,int vertical,int alpha){
 d.PushOpacity(alpha/100.0);
 for(int j=0;j<(top?4:3);j++){
 d.PushTransform(new RotateTransform(angle+90*j));
 double h=width/2.0+o,r=round?h:0;
 d.DrawRoundedRectangle(b,null,new Rect(gap-o,-h,(j%2==0?length:vertical)+2*o,2*h),r,r);d.Pop();}
 d.Pop();}
 public static BitmapSource Decode(string data){
 if(String.IsNullOrEmpty(data))return null;
 try{using(var ms=new MemoryStream(Convert.FromBase64String(data))){
 var b=new BitmapImage();b.BeginInit();b.CacheOption=BitmapCacheOption.OnLoad;b.StreamSource=ms;b.EndInit();b.Freeze();return b;}}
 catch{return null;}}
 public static string Encode(BitmapSource b){
 using(var ms=new MemoryStream()){var enc=new PngBitmapEncoder();enc.Frames.Add(BitmapFrame.Create(b));enc.Save(ms);return Convert.ToBase64String(ms.ToArray());}}
}
class Mira {
 static bool english;
 static string L(string ru,string en){return english?en:ru;}
 bool ChooseLanguage(){
 var dialog=new Window{Title="Crosshair Mira • Beta",WindowStartupLocation=WindowStartupLocation.CenterScreen,ResizeMode=ResizeMode.NoResize,
 Width=450,Height=268,Background=w.Background,Foreground=w.Foreground,FontFamily=w.FontFamily,FontSize=15,Icon=w.Icon};
 dialog.Resources[typeof(Button)]=w.FindResource(typeof(Button));
 var layout=new StackPanel{Margin=new Thickness(26,22,26,20)};
 dialog.Content=layout;
 var brand=new StackPanel{Orientation=Orientation.Horizontal,HorizontalAlignment=HorizontalAlignment.Center};
 brand.Children.Add(new System.Windows.Controls.Image{Source=w.Icon,Width=28,Height=28});
 brand.Children.Add(new TextBlock{Text="Crosshair Mira",FontWeight=FontWeights.SemiBold,Margin=new Thickness(8,0,0,0),VerticalAlignment=VerticalAlignment.Center,Foreground=B("#5EF2BA")});
 layout.Children.Add(brand);
 layout.Children.Add(new TextBlock{Text="Choose language",FontSize=25,FontWeight=FontWeights.SemiBold,HorizontalAlignment=HorizontalAlignment.Center,Margin=new Thickness(0,14,0,2)});
 layout.Children.Add(new TextBlock{Text="Выберите язык",Foreground=B("#B7BFCC"),HorizontalAlignment=HorizontalAlignment.Center});
 var choices=new System.Windows.Controls.Primitives.UniformGrid{Columns=2,Height=54,Margin=new Thickness(0,22,0,0)};
 foreach(bool en in new[]{true,false}){
 bool choice=en;
 var button=Make(en?"English":"Русский",delegate{english=choice;dialog.DialogResult=true;});
 button.FontSize=17;button.FontWeight=FontWeights.SemiBold;button.Focusable=true;
 button.Margin=new Thickness(5,0,5,0);Mark(button,true);choices.Children.Add(button);}
 layout.Children.Add(choices);
 dialog.PreviewKeyDown+=(s,e)=>{if(e.Key==Key.Escape)dialog.Close();};
 return dialog.ShowDialog()==true;
 }

 [DllImport("user32.dll")]static extern bool SetProcessDPIAware();
 [DllImport("user32.dll")]static extern int GetWindowLong(IntPtr h,int n);
 [DllImport("user32.dll")]static extern int SetWindowLong(IntPtr h,int n,int v);
 [DllImport("user32.dll")]static extern bool SetWindowPos(IntPtr h,IntPtr z,int x,int y,int w,int a,int flags);
 [DllImport("user32.dll")]static extern bool RegisterHotKey(IntPtr h,int id,int mods,int key);
 [DllImport("user32.dll")]static extern bool UnregisterHotKey(IntPtr h,int id);
 Window w,overlay; IntPtr hwnd,oh; Config c=new Config(); Sight preview,sight;
 int page,hot; bool capture; DispatcherTimer timer=new DispatcherTimer();
 static string file=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"CrosshairMira","config.xml");
 static void Migrate(){
 string dir=Path.GetDirectoryName(file);
 if(!String.Equals(dir,Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"CrosshairMira")))return;
 string old=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"MiraCrosshair");
 Directory.CreateDirectory(dir);
 foreach(var name in new[]{"config.xml","presets.xml"})
 if(File.Exists(Path.Combine(old,name))&&!File.Exists(Path.Combine(dir,name)))File.Copy(Path.Combine(old,name),Path.Combine(dir,name));
 }
 XmlSerializer xml=new XmlSerializer(typeof(Config));
 T Get<T>(string name) where T:class{return w.FindName(name) as T;}
 Button Btn(string name){return Get<Button>(name);}
 StackPanel PanelOf(string name){return Get<StackPanel>(name);}
 static Brush B(string s){return Sight.B(s);}
 static void Mark(Button b,bool on){
 b.Background=B(on?"#203E37":"#252931");b.Foreground=B(on?"#5EF2BA":"#E3E7EF");b.BorderBrush=B(on?"#397861":"#252931");}
 static Button Make(object label,Action click){
 Button b=new Button{Content=label,Margin=new Thickness(2,0,2,0),Focusable=false};b.Click+=delegate{click();};return b;}
 void Save(){
 timer.Stop();
 try{Directory.CreateDirectory(Path.GetDirectoryName(file));using(var f=File.Create(file+".tmp")){
 var saved=c.Copy();saved.English=english;
 if(manualVisibility.HasValue)saved.Visible=manualVisibility.Value;
 xml.Serialize(f,saved);}
 if(File.Exists(file))File.Replace(file+".tmp",file,null);else File.Move(file+".tmp",file);}
 catch{Get<TextBlock>("keys").Text=L("Не удалось сохранить настройки","Could not save settings.");}}
 Slider pixelSlider;
 TextBox pixelText;
 bool syncingSize;
 void SyncSize(){
 if(pixelSlider==null||c.Mode>=2)return;
 double side=c.BaseSize();
 syncingSize=true;
 try{
 pixelSlider.Minimum=side>0?1:0;
 pixelSlider.Maximum=Math.Round(side*10.24,MidpointRounding.AwayFromZero);
 pixelSlider.Value=side>0?Math.Max(1,Math.Round(side*c.Scale/100.0,MidpointRounding.AwayFromZero)):0;
 pixelText.IsEnabled=pixelSlider.IsEnabled=side>0;
 pixelText.ToolTip=side>0?L("От 1 до ","From 1 to ")+pixelSlider.Maximum+L(" px по большей стороне с обводкой. Enter — принять, Esc — отменить."," px along the longest side, including the outline. Enter to apply, Esc to cancel."):L("Включите линии, кольцо или точку.","Enable lines, the ring or the dot.");
 }finally{syncingSize=false;}
 }
 void Changed(){
 SyncSize();
 var filtering=c.Mode==2?BitmapScalingMode.NearestNeighbor:BitmapScalingMode.HighQuality;RenderOptions.SetBitmapScalingMode(preview,filtering);RenderOptions.SetBitmapScalingMode(sight,filtering);preview.c=sight.c=c;preview.zoom=c.Zoom;preview.InvalidateVisual();sight.InvalidateVisual();
 Btn("power").Content=c.Visible?L("●   Прицел включён","●   Crosshair on"):L("○   Прицел выключен","○   Crosshair off");Mark(Btn("power"),c.Visible);
 if(c.Visible){if(!overlay.IsVisible)overlay.Show();Position();}else overlay.Hide();
 timer.Stop();timer.Start();}
 void Position(){
 var screens=F.Screen.AllScreens;
 if(c.Monitor<0||c.Monitor>=screens.Length)c.Monitor=0;
 var s=screens[c.Monitor];var a=s.Bounds;
 Btn("monitor").Content=(c.Monitor+1)+(s.Primary?L("  •  Основной","  •  Primary"):L("  •  Экран","  •  Display"))+"   "+a.Width+" × "+a.Height+"   ▾";
 c.X=Clamp(c.X,-a.Width/2,(a.Width-1)/2);c.Y=Clamp(c.Y,-a.Height/2,(a.Height-1)/2);
 Btn("place").ToolTip="X "+c.X+"   Y "+c.Y;
 int span=2*Extent();int width=span+(a.Width%2),height=span+(a.Height%2);
 SetWindowPos(oh,new IntPtr(-1),a.Left+(a.Width-width)/2+c.X,a.Top+(a.Height-height)/2+c.Y,width,height,16);
 }
 StackPanel Number(Slider slider,string unit,int digits=4){
 var group=new StackPanel{Orientation=Orientation.Horizontal,VerticalAlignment=VerticalAlignment.Center,Margin=new Thickness(9,0,0,0)};
 var input=new TextBox{Text=((int)slider.Value).ToString(),Tag="number",Width=digits==4?55:36,Height=27,FontSize=14,
 FontFamily=new FontFamily("Segoe UI"),TextAlignment=TextAlignment.Center,VerticalContentAlignment=VerticalAlignment.Center,
 Background=B("#242931"),Foreground=B("#F1F4FA"),BorderBrush=B("#414954"),CaretBrush=Brushes.White,SelectionBrush=B("#359F84"),
 ToolTip=L("От ","From ")+slider.Minimum+L(" до "," to ")+slider.Maximum+L("   •   Enter — принять, Esc — отменить","   •   Enter to apply, Esc to cancel")};
 group.Children.Add(input);
 var label=Label(unit.Trim());label.Width=unit=="×"?14:23;label.Margin=new Thickness(4,0,0,0);label.FontSize=12;group.Children.Add(label);
 int start=(int)slider.Value;
 bool busy=false;
 Action sync=delegate{busy=true;input.Text=((int)slider.Value).ToString();busy=false;};
 input.PreviewMouseLeftButtonDown+=(s,e)=>{if(!input.IsKeyboardFocusWithin){e.Handled=true;input.Focus();}};
 input.GotKeyboardFocus+=delegate{start=(int)slider.Value;input.SelectAll();input.BorderBrush=B("#5EF2BA");};
 input.TextChanged+=delegate{
 if(busy)return;
 int value;
 if(int.TryParse(input.Text,out value)&&value>=slider.Minimum&&value<=slider.Maximum){
 input.BorderBrush=B("#5EF2BA");busy=true;slider.Value=value;busy=false;
 }else input.BorderBrush=B("#F48980");};
 input.LostKeyboardFocus+=delegate{
 int value;
 if(!int.TryParse(input.Text,out value)||value<slider.Minimum||value>slider.Maximum)slider.Value=start;
 sync();input.BorderBrush=B("#414954");};
 input.PreviewKeyDown+=(s,e)=>{
 if(e.Key==Key.Escape){slider.Value=start;sync();}
 else if(e.Key!=Key.Enter)return;
 e.Handled=true;Keyboard.ClearFocus();};
 slider.ValueChanged+=delegate{if(!busy)sync();};
 return group;
 }
 void Row(StackPanel p,string name,string field,int min,int max,string suffix){
 var f=typeof(Config).GetField(field);
 DockPanel line=new DockPanel{Height=37};p.Children.Add(line);
 line.Children.Add(new TextBlock{Text=name,Width=158,VerticalAlignment=VerticalAlignment.Center});
 var slider=new Slider{Minimum=min,Maximum=max,Value=field=="Scale"?1:(int)f.GetValue(c),Focusable=false,VerticalAlignment=VerticalAlignment.Center};
 var value=Number(slider,suffix);DockPanel.SetDock(value,Dock.Right);line.Children.Add(value);
 if(field=="Scale"){
 pixelSlider=slider;pixelText=(TextBox)value.Children[0];SyncSize();}
 if(field=="Scale"||field=="ArtSize"){
 slider.ToolTip=L("Колесо мыши для точной настройки","Use the mouse wheel for fine adjustments");
 slider.PreviewMouseWheel+=(s,e)=>{slider.Value=Clamp((int)slider.Value+Math.Sign(e.Delta),(int)slider.Minimum,(int)slider.Maximum);e.Handled=true;};}
 slider.ValueChanged+=delegate{
 if(field=="Scale"){
 if(syncingSize||pixelSlider!=slider)return;
 double side=c.BaseSize();if(side<=0)return;
 c.Scale=slider.Value==slider.Maximum?1024.0:100.0*slider.Value/side;
 }else f.SetValue(c,(int)slider.Value);
 Changed();};line.Children.Add(slider);
 }
 void Toggle(StackPanel p,string name,string field){
 var f=typeof(Config).GetField(field);
 var row=new DockPanel{Height=37};p.Children.Add(row);
 row.Children.Add(new TextBlock{Text=name,VerticalAlignment=VerticalAlignment.Center});
 bool on=(bool)f.GetValue(c);
 var b=Make(on?L("Вкл","On"):L("Выкл","Off"),delegate{f.SetValue(c,!on);Details();Changed();});
 b.HorizontalAlignment=HorizontalAlignment.Right;b.VerticalAlignment=VerticalAlignment.Center;b.Width=72;b.Padding=new Thickness(6,2,6,3);Mark(b,on);row.Children.Add(b);}
 void Details(){
 if(c.Mode!=0){More();return;}
 var tabs=Get<Panel>("tabs");tabs.Children.Clear();
 foreach(var title in new[]{L("Линии","Lines"),L("Точка","Dot"),L("Кольцо","Ring")}){
 int index=tabs.Children.Count;var b=Make(title,delegate{page=index;Details();});Mark(b,page==index);tabs.Children.Add(b);}
 var p=PanelOf("details");p.Children.Clear();
 if(page==0){
 Toggle(p,L("Показывать линии","Show lines"),"Lines");Row(p,L("Длина","Length"),"Length",1,40," px");Row(p,L("Толщина","Thickness"),"Width",1,16," px");Row(p,L("Зазор","Gap"),"Gap",0,30," px");Row(p,L("Поворот","Rotation"),"Angle",0,180,"°");
 var row=new StackPanel{Orientation=Orientation.Horizontal,Height=34};p.Children.Add(row);
 var top=Make(L("Верхняя линия","Top line"),delegate{c.Top=!c.Top;Details();Changed();});Mark(top,c.Top);row.Children.Add(top);
 var round=Make(L("Скругление","Rounded ends"),delegate{c.Round=!c.Round;Details();Changed();});Mark(round,c.Round);row.Children.Add(round);
 }else if(page==1){Toggle(p,L("Показывать точку","Show dot"),"Dot");Row(p,L("Диаметр","Diameter"),"Diameter",1,36," px");}
 else{Toggle(p,L("Показывать кольцо","Show ring"),"Ring");Row(p,L("Радиус","Radius"),"Radius",2,60," px");Row(p,L("Толщина","Thickness"),"Rim",1,14," px");}
 }
 Config Preset(int n){
 var a=new Config();
 if(n==1){a.Lines=false;a.Dot=true;a.Diameter=6;}
 if(n==2){a.Lines=false;a.Ring=a.Dot=true;a.Radius=10;}
 if(n==3){a.Top=false;a.Dot=true;a.Gap=6;}
 if(n==4){a.Angle=45;a.Round=true;a.Width=3;}
 if(n==5){a.Ring=true;a.Dot=true;a.Length=8;a.Gap=10;a.Radius=13;}
 return a;}
 void Palette(){
 var p=PanelOf("palette");p.Children.Clear();
 foreach(string color in new[]{"#5EF2BA","#45DFFF","#987BFF","#FF659B","#FF4949","#FFCE42","#FFFFFF","#111111"}){
 string v=color;var b=Make("",delegate{c.Color=v;Palette();Changed();});
 b.Padding=new Thickness(0);b.Width=29;b.Height=29;b.Background=B(v);b.Margin=new Thickness(0,0,7,0);
 if(c.Color==v){b.Content="✓";b.Foreground=v=="#111111"?Brushes.White:Brushes.Black;b.FontWeight=FontWeights.Bold;}
 p.Children.Add(b);}
 Btn("picker").Content=c.Color+"  +";}
 void Scene(){
 Get<Border>("scene").Background=c.Background==0?(Brush)new RadialGradientBrush(Color.FromRgb(39,59,68),Color.FromRgb(21,29,38)):B(c.Background==1?"#E2E6ED":"#07090C");
 Btn("back").Content=new[]{L("Сетка","Grid"),L("Светлый","Light"),L("Тёмный","Dark")}[c.Background]+"  ↻";
 var p=PanelOf("zooms");p.Children.Clear();
 var scale=new Slider{Minimum=1,Maximum=8,Value=c.Zoom};
 foreach(int n in new[]{1,2,4,8}){int z=n;var b=Make(n+"×",delegate{scale.Value=z;});b.Tag=z;Mark(b,c.Zoom==n);p.Children.Add(b);}
 p.Children.Add(Number(scale,"×",2));
 scale.ValueChanged+=delegate{c.Zoom=(int)scale.Value;foreach(var el in p.Children){var b=el as Button;if(b!=null)Mark(b,(int)b.Tag==c.Zoom);}Changed();};}
 Library library=new Library();
 XmlSerializer serializer=new XmlSerializer(typeof(Library));
 string LibraryPath{get{return Path.Combine(Path.GetDirectoryName(file),"presets.xml");}}
 void LoadLibrary(){
 if(!File.Exists(LibraryPath))return;
 using(var input=File.OpenRead(LibraryPath)){
 var loaded=(Library)serializer.Deserialize(input);
 foreach(var e in loaded.Items){
 if(e==null||e.Style==null||String.IsNullOrWhiteSpace(e.Name))throw new InvalidDataException();
 B(e.Style.Color);
 }
 library=loaded;}
 }
 void Commit(Library next){
 string path=LibraryPath;
 Directory.CreateDirectory(Path.GetDirectoryName(path));
 using(var output=File.Create(path+".tmp"))serializer.Serialize(output,next);
 if(File.Exists(path))File.Replace(path+".tmp",path,null);else File.Move(path+".tmp",path);
 library=next;
 }
 void Store(string name,Entry replace){
 name=name.Trim();
 if(name.Length==0||name.Length>36)throw new ArgumentException(L("Введите название от 1 до 36 символов.","Enter a name between 1 and 36 characters."));
 if(library.Items.Exists(e=>e!=replace&&String.Equals(name,e.Name,StringComparison.OrdinalIgnoreCase)))
 throw new ArgumentException(L("Такое имя уже есть. Выберите другое или нажмите «Обновить».","That name is taken. Choose a different name or click Update."));
 var next=new Library();next.Items.AddRange(library.Items);
 var item=new Entry{Name=name,Style=c.Copy()};
 if(c.Mode!=2)item.Style.Drawing=null;
 if(c.Mode!=3)item.Style.Picture=null;
 if((c.Mode==3&&c.Picture==null)||(c.Mode==2&&c.Drawing==null))throw new ArgumentException(L("Сначала нарисуйте прицел или загрузите картинку.","Draw a crosshair or load an image first."));
 if(replace==null)next.Items.Insert(0,item);else next.Items[next.Items.IndexOf(replace)]=item;
 Commit(next);
 }
 void DeleteEntry(Entry entry){
 var next=new Library();next.Items.AddRange(library.Items);next.Items.Remove(entry);Commit(next);
 }
 void ApplyEntry(Entry entry){
 var a=entry.Style.Copy();
 if(a.Mode!=2){a.Drawing=c.Drawing;a.Canvas=c.Canvas;}else strokes.Clear();
 if(a.Mode!=3)a.Picture=c.Picture;
 a.X=c.X;a.Y=c.Y;a.Visible=c.Visible;a.Monitor=c.Monitor;a.Background=c.Background;a.Zoom=c.Zoom;a.Mods=c.Mods;a.Vk=c.Vk;
 c=a;page=a.Lines?0:a.Ring?2:1;Build();Save();
 }
 void OpenLibrary(){
 try{LoadLibrary();}catch{MessageBox.Show(w,L("Не удалось открыть файл пресетов. Файл оставлен без изменений.","Could not open the presets file. The file is unchanged."),"Crosshair Mira");return;}
 var dialog=w;View(1);
 var layout=new DockPanel{Margin=new Thickness(10)};Get<Border>("extra").Child=layout;
 var header=new StackPanel();DockPanel.SetDock(header,Dock.Top);layout.Children.Add(header);
 header.Children.Add(new TextBlock{Text=L("Мои пресеты","My presets"),FontSize=22,FontWeight=FontWeights.SemiBold});
 header.Children.Add(new TextBlock{Text=L("Сохранить текущий прицел","Save the current crosshair"),Foreground=B("#A2A9B6"),Margin=new Thickness(0,14,0,7)});
 var input=new DockPanel{Height=36};header.Children.Add(input);
 var name=new TextBox{MaxLength=36,Background=B("#21252C"),Foreground=Brushes.White,CaretBrush=Brushes.White,BorderBrush=B("#454B57"),Padding=new Thickness(9,0,9,0),VerticalContentAlignment=VerticalAlignment.Center};
 var note=new TextBlock{FontSize=13,Margin=new Thickness(0,7,0,10),TextWrapping=TextWrapping.Wrap};header.Children.Add(note);
 var list=new StackPanel();
 var scroll=new ScrollViewer{Content=list,VerticalScrollBarVisibility=ScrollBarVisibility.Auto,HorizontalScrollBarVisibility=ScrollBarVisibility.Disabled};layout.Children.Add(scroll);
 Action refresh=null;
 Action<Action,string> perform=(act,msg)=>{
 try{act();refresh();note.Foreground=B("#5EF2BA");note.Text=msg;}
 catch(Exception ex){note.Foreground=B("#FF9196");note.Text=ex is ArgumentException?ex.Message:L("Не удалось записать файл пресетов.","Could not save the presets file.");}};
 var save=Make(L("+  Сохранить","+  Save"),delegate{perform(delegate{Store(name.Text,null);name.Clear();scroll.ScrollToTop();},L("Пресет сохранён","Preset saved"));});
 Mark(save,true);save.Margin=new Thickness(10,0,0,0);DockPanel.SetDock(save,Dock.Right);input.Children.Add(save);input.Children.Add(name);
 refresh=delegate{
 list.Children.Clear();
 if(library.Items.Count==0)list.Children.Add(new TextBlock{Text=L("Здесь появятся сохранённые прицелы","Your saved crosshairs will appear here"),HorizontalAlignment=HorizontalAlignment.Center,Margin=new Thickness(0,64,0,0),Foreground=B("#A2A9B6")});
 foreach(var item in library.Items){
 Entry e=item;
 var row=new DockPanel{Height=48};
 list.Children.Add(new Border{Background=B("#21252C"),CornerRadius=new CornerRadius(8),Margin=new Thickness(0,0,3,7),Padding=new Thickness(7),Child=row});
 var icon=new Sight{c=e.Style,Width=48,Height=48,ClipToBounds=true,zoom=Math.Min(1.4,2100.0/(e.Style.Scale*(Math.Max(e.Style.Lines?e.Style.Length+e.Style.Gap:0,Math.Max(e.Style.Ring?e.Style.Radius+e.Style.Rim:0,e.Style.Dot?e.Style.Diameter/2:0))+e.Style.Outline+1)))};
 if(e.Style.Mode>=2)icon.zoom=42.0/e.Style.ArtSize;row.Children.Add(icon);
 var actions=new StackPanel{Orientation=Orientation.Horizontal,VerticalAlignment=VerticalAlignment.Center};DockPanel.SetDock(actions,Dock.Right);row.Children.Add(actions);
 var apply=Make(L("Применить","Apply"),delegate{ApplyEntry(e);View(0);});Mark(apply,true);actions.Children.Add(apply);
 actions.Children.Add(Make(L("Обновить","Update"),delegate{
 if(MessageBox.Show(dialog,L("Заменить «","Replace “")+e.Name+L("» текущим прицелом?","” with the current crosshair?"),"Crosshair Mira",MessageBoxButton.YesNo,MessageBoxImage.Question,MessageBoxResult.No)==MessageBoxResult.Yes)
 perform(delegate{Store(e.Name,e);},L("Пресет обновлён","Preset updated"));}));
 var remove=Make(L("Удалить","Delete"),delegate{
 if(MessageBox.Show(dialog,L("Удалить пресет «","Delete preset “")+e.Name+L("»?","”?"),"Crosshair Mira",MessageBoxButton.YesNo,MessageBoxImage.Question,MessageBoxResult.No)==MessageBoxResult.Yes)
 perform(delegate{DeleteEntry(e);},L("Пресет удалён","Preset deleted"));});remove.Foreground=B("#FF9196");actions.Children.Add(remove);
 row.Children.Add(new TextBlock{Text=e.Name,ToolTip=e.Name,Margin=new Thickness(8,0,6,0),VerticalAlignment=VerticalAlignment.Center,TextTrimming=TextTrimming.CharacterEllipsis});
 }};
 refresh();name.Focus();
 }
 static int Clamp(int x,int a,int b){return Math.Max(a,Math.Min(b,x));}
 static TextBlock Label(string s){return new TextBlock{Text=s,Foreground=B("#AFBAC8"),VerticalAlignment=VerticalAlignment.Center,TextWrapping=TextWrapping.Wrap};}
 void Bookmark(Button button,int n,int active){
 int depth=Math.Min(3,Math.Abs(n-active));
 bool on=depth==0;
 button.Template=(ControlTemplate)w.FindResource("tabCap");
 button.Background=B(new[]{"#20443B","#282E37","#222730","#1C2129"}[depth]);
 button.Foreground=B(on?"#72FFCC":"#C5CDDA");
 button.BorderBrush=B(on?"#5EF2BA":"#46505D");
 button.FontWeight=on?FontWeights.SemiBold:FontWeights.Normal;
 button.Width=new[]{218,156,262,234}[n];
 button.Margin=new Thickness(-18,on?0:4+depth,-18,0);
 button.Padding=new Thickness(n>active?30:0,1,n<active?30:0,0);
 Panel.SetZIndex(button,10-depth);
 }
 int currentView;
 bool? manualVisibility;
 static string startupKey=@"Software\Microsoft\Windows\CurrentVersion\Run";
 const string startupName="Crosshair Mira";
 static string StartupCommand(bool hidden){
 return "\""+Assembly.GetExecutingAssembly().Location+"\" --startup"+(hidden?" --hidden":"");
 }
 static int StartupState(){
 using(var key=Microsoft.Win32.Registry.CurrentUser.OpenSubKey(startupKey)){
 string line=key==null?null:key.GetValue(startupName) as string;
 if(String.Equals(line,StartupCommand(true),StringComparison.OrdinalIgnoreCase))return 2;
 return String.Equals(line,StartupCommand(false),StringComparison.OrdinalIgnoreCase)?1:0;
 }}
 void SetStartup(int state){
 try{
 using(var key=Microsoft.Win32.Registry.CurrentUser.CreateSubKey(startupKey)){
 if(state==0)key.DeleteValue(startupName,false);
 else{
 var cmd=StartupCommand(state==2);
 if(cmd.Length>260)throw new IOException(L("Переместите приложение в папку с более коротким путём.","Move the app to a folder with a shorter path."));
 key.SetValue(startupName,cmd,Microsoft.Win32.RegistryValueKind.String);
 }}
 if(StartupState()!=state)throw new IOException();
 Save();View(4);
 }catch(Exception e){MessageBox.Show(w,L("Не удалось изменить автозапуск. ","Could not change startup settings. ")+e.Message,"Crosshair Mira");}
 }
 void OpenPresetFolder(){
 try{
 string dir=Path.GetDirectoryName(LibraryPath);
 Directory.CreateDirectory(dir);
 System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo{FileName=dir,UseShellExecute=true,Verb="open"});
 }catch(Exception e){MessageBox.Show(w,L("Не удалось открыть папку. ","Could not open folder. ")+e.Message,"Crosshair Mira");}
 }
 void LanguageChange(bool en){
 english=en;
 Localize();Build();View(4);
 Hint(hot==0?L("Сочетание занято. Выберите другое.","Shortcut in use. Choose another one."):null);
 Save();
 }
 Button Switch(string name,bool on,bool enabled,Action click){
 var dot=new System.Windows.Shapes.Ellipse{Width=18,Height=18,Fill=B(on?"#10352C":"#CDD5DF"),HorizontalAlignment=on?HorizontalAlignment.Right:HorizontalAlignment.Left};
 var track=new Border{Width=48,Height=26,CornerRadius=new CornerRadius(14),Background=B(on?"#5EF2BA":"#414854"),Padding=new Thickness(4),Child=dot};
 var button=Make(track,click);
 button.Name=name;button.IsEnabled=enabled;button.Padding=new Thickness(6);
 button.Background=button.BorderBrush=Brushes.Transparent;
 System.Windows.Automation.AutomationProperties.SetName(button,name+" "+(on?L("Вкл","On"):L("Выкл","Off")));
 return button;
 }
 void SettingRow(StackPanel parent,string title,string hint,FrameworkElement control,bool enabled=true){
 var row=new DockPanel{Height=94,Opacity=enabled?1:.48,Margin=new Thickness(2,0,2,0)};
 DockPanel.SetDock(control,Dock.Right);control.VerticalAlignment=VerticalAlignment.Center;
 row.Children.Add(control);
 var text=new StackPanel{VerticalAlignment=VerticalAlignment.Center,Margin=new Thickness(0,0,24,0)};
 text.Children.Add(new TextBlock{Text=title,FontSize=16,FontWeight=FontWeights.SemiBold});
 var help=Label(hint);help.Margin=new Thickness(0,5,0,0);text.Children.Add(help);
 row.Children.Add(text);parent.Children.Add(row);
 }
 void Settings(Border host){
 int state=0;bool available=true;
 try{state=StartupState();}catch{available=false;}
 var list=new StackPanel{Margin=new Thickness(22,12,22,0)};host.Child=list;
 list.Children.Add(new TextBlock{Text=L("Настройки приложения","App settings"),FontSize=24,FontWeight=FontWeights.SemiBold,Margin=new Thickness(0,0,0,16)});
 Action divider=()=>list.Children.Add(new Border{Height=1,Background=B("#30353E")});
 divider();
 SettingRow(list,L("Автозапуск с Windows","Start with Windows"),
 available?L("Открывать редактор свёрнутым при входе в Windows.","Start the editor minimized when you sign in to Windows."):L("Нет доступа к параметрам автозапуска.","Startup settings are unavailable."),
 Switch("Startup",state>0,available,delegate{SetStartup(state==0?1:0);}),available);
 divider();
 SettingRow(list,L("Запускать со скрытым прицелом","Start with the crosshair hidden"),
 state==0?L("Сначала включите автозапуск с Windows.","Enable Start with Windows first."):L("При автозапуске прицел останется скрытым, пока вы его не включите.","On automatic startup, the crosshair stays hidden until you turn it on."),
 Switch("StartHidden",state==2,state>0,delegate{SetStartup(state==1?2:1);}),state>0);
 divider();
 var langs=new StackPanel{Orientation=Orientation.Horizontal};
 foreach(bool en in new[]{true,false}){
 bool choice=en;var b=Make(choice?"English":"Русский",delegate{if(choice!=english)LanguageChange(choice);});
 Mark(b,choice==english);b.Width=100;b.Height=36;langs.Children.Add(b);}
 SettingRow(list,L("Язык интерфейса","Language"),L("Язык изменится сразу. При автозапуске используется последний выбор.","Changes take effect immediately. Automatic startup uses your last choice."),langs);
 divider();
 var open=Make(L("Открыть папку","Open folder"),OpenPresetFolder);open.Height=36;open.Width=150;open.ToolTip=Path.GetDirectoryName(LibraryPath);
 SettingRow(list,L("Папка с пресетами","Presets folder"),L("Ваши прицелы хранятся в файле presets.xml.","Your saved crosshairs are stored in presets.xml."),open);
 }
 void View(int index){
 currentView=index;Mark(Btn("gear"),index==4);
 if(capture)Hint();
 var panel=PanelOf("nav");panel.Children.Clear();
 foreach(string title in new[]{L("Настройка прицела","Crosshair settings"),L("Пресеты","Presets"),L("Прицелы сообщества   WIP","Community crosshairs   WIP"),L("Прицелы мастерской   WIP","Workshop crosshairs   WIP")}){
 int n=panel.Children.Count;
 var button=Make(title,delegate{if(n==1)OpenLibrary();else View(n);});
 Bookmark(button,n,index);
 panel.Children.Add(button);}
 var extra=Get<Border>("extra");extra.Child=null;
 extra.Visibility=index==0?Visibility.Collapsed:Visibility.Visible;
 Get<Grid>("editor").Visibility=index==0?Visibility.Visible:Visibility.Collapsed;
 Btn("reset").Visibility=index==0?Visibility.Visible:Visibility.Collapsed;
 Btn("saveAs").Visibility=(index==1||index==4)?Visibility.Collapsed:Visibility.Visible;
 if(index==4){Settings(extra);return;}
 if(index>=2){
 var p=new StackPanel{HorizontalAlignment=HorizontalAlignment.Center,VerticalAlignment=VerticalAlignment.Center};
 p.Children.Add(new TextBlock{Text=index==2?L("Прицелы сообщества","Community crosshairs"):L("Прицелы из мастерской","Workshop crosshairs"),FontSize=26,HorizontalAlignment=HorizontalAlignment.Center});
 p.Children.Add(new TextBlock{Text=L("WIP   ·   Раздел в разработке","WIP   ·   Coming soon"),Foreground=B("#5EF2BA"),Margin=new Thickness(0,14,0,0),HorizontalAlignment=HorizontalAlignment.Center});
 extra.Child=p;}
 }
 void Pick(StackPanel p,string title,string field){
 var f=typeof(Config).GetField(field);string color=(string)f.GetValue(c);
 var b=Make(title+"     "+color,delegate{
 using(var dlg=new F.ColorDialog{FullOpen=true,Color=System.Drawing.ColorTranslator.FromHtml(color)}){
 if(dlg.ShowDialog()==F.DialogResult.OK){f.SetValue(c,String.Format("#{0:X2}{1:X2}{2:X2}",dlg.Color.R,dlg.Color.G,dlg.Color.B));Details();Changed();}}});
 b.BorderBrush=B(color);b.Margin=new Thickness(0,5,0,5);p.Children.Add(b);}
 void More(){
 var t=Get<System.Windows.Controls.Primitives.UniformGrid>("tabs");t.Children.Clear();
 var p=PanelOf("details");p.Children.Clear();
 if(c.Mode==2){Paint(p);return;}
 if(c.Mode==3){Picture(p);return;}
 foreach(var title in new[]{L("Внутренние","Inner lines"),L("Внешние","Outer lines"),L("Центр и контур","Center & outline")}){
 int n=t.Children.Count;var b=Make(title,delegate{page=n;Details();Get<ScrollViewer>("detailScroll").ScrollToTop();});Mark(b,n==page);t.Children.Add(b);}
 if(page==2){
 Toggle(p,L("Точка","Dot"),"Dot");Toggle(p,L("Квадратная точка","Square dot"),"Square");Row(p,L("Диаметр","Diameter"),"Diameter",1,36," px");Row(p,L("Видимость точки","Dot opacity"),"DotAlpha",0,100," %");
 Toggle(p,L("Кольцо","Ring"),"Ring");Row(p,L("Радиус","Radius"),"Radius",2,60," px");Row(p,L("Толщина","Thickness"),"Rim",1,14," px");Row(p,L("Видимость кольца","Ring opacity"),"RingAlpha",0,100," %");
 Pick(p,L("Цвет обводки","Outline color"),"EdgeColor");Row(p,L("Видимость контура","Outline opacity"),"EdgeAlpha",0,100," %");return;}
 bool outer=page==1;string prefix=outer?"Outer":"";
 Toggle(p,outer?L("Внешние линии","Outer lines"):L("Внутренние линии","Inner lines"),outer?"Outer":"Lines");
 if(outer)Pick(p,L("Цвет внешних линий","Outer line color"),"OuterColor");
 Row(p,L("Непрозрачность","Opacity"),outer?"OuterAlpha":"InnerAlpha",0,100," %");
 Toggle(p,L("Раздельная длина по осям","Separate horizontal and vertical lengths"),prefix+"Split");
 bool split=outer?c.OuterSplit:c.Split;
 Row(p,split?L("Длина по X","Horizontal length"):L("Длина","Length"),prefix+"Length",1,40," px");
 if(split)Row(p,L("Длина по Y","Vertical length"),prefix+"Vertical",1,40," px");
 Row(p,L("Толщина","Thickness"),prefix+"Width",1,16," px");Row(p,L("Зазор","Gap"),prefix+"Gap",0,outer?48:30," px");Row(p,L("Поворот","Rotation"),prefix+"Angle",0,180,"°");
 Toggle(p,L("Верхняя линия","Top line"),prefix+"Top");Toggle(p,L("Скругление","Rounded ends"),prefix+"Round");
 }
 static string Import(string path){
 if(new FileInfo(path).Length>20971520)throw new InvalidDataException();
 using(var stream=File.OpenRead(path)){
 var frame=BitmapFrame.Create(stream,BitmapCreateOptions.DelayCreation,BitmapCacheOption.None);
 int width=frame.PixelWidth,height=frame.PixelHeight;
 if(width<1||height<1||(long)width*height>32000000)throw new InvalidDataException();
 stream.Position=0;
 var img=new BitmapImage();img.BeginInit();img.CacheOption=BitmapCacheOption.OnLoad;img.StreamSource=stream;
 if(Math.Max(width,height)>1024){if(width>=height)img.DecodePixelWidth=1024;else img.DecodePixelHeight=1024;}
 img.EndInit();img.Freeze();return Sight.Encode(img);}
 }
 void Picture(StackPanel p){
 var icon=Sight.Decode(c.Picture);
 if(icon!=null){
 p.Children.Add(new System.Windows.Controls.Image{Source=icon,Height=136,Margin=new Thickness(0,0,0,12)});
 }
 var load=Make(icon==null?L("Выбрать картинку…","Choose image…"):L("Заменить картинку…","Replace image…"),delegate{
 var dlg=new Microsoft.Win32.OpenFileDialog{Filter=L("Изображения|*.png;*.jpg;*.jpeg;*.bmp;*.gif","Images|*.png;*.jpg;*.jpeg;*.bmp;*.gif")};
 if(dlg.ShowDialog(w)!=true)return;
 try{c.Picture=Import(dlg.FileName);Details();Changed();}
 catch{MessageBox.Show(w,L("Не удалось открыть изображение. Проверьте формат и размер файла.","Could not open the image. Check the file format and size."),"Crosshair Mira");}});
 Mark(load,true);load.Height=42;p.Children.Add(load);
 var help=Label(L("PNG, JPG, BMP или GIF (первый кадр) до 20 МБ и 32 Мп. Для прозрачного фона выберите PNG. Картинка сохраняется внутри пресета.","PNG, JPG, BMP or GIF (first frame), up to 20 MB and 32 MP. Use PNG for transparency. Each preset stores its own copy of the image."));help.Margin=new Thickness(2,12,2,12);p.Children.Add(help);
 if(icon!=null)p.Children.Add(Make(L("Убрать картинку","Remove image"),delegate{c.Picture=null;Details();Changed();}));
 }
 readonly System.Collections.Generic.List<Tuple<string,int,int>> strokes=new System.Collections.Generic.List<Tuple<string,int,int>>();
 bool erase,mirror;int brushSize=1;
 void Remember(){
 long chars=0;
 for(int i=strokes.Count-1;i>=0;i--){
 chars+=strokes[i].Item1==null?0:strokes[i].Item1.Length;
 if(chars>16000000||strokes.Count-i>=100){strokes.RemoveRange(0,i+1);break;}
 }
 strokes.Add(Tuple.Create(c.Drawing,c.Canvas.Width,c.Canvas.Height));
 }
 static int[] ResizePixels(int[] old,int w0,int h0,int width,int height,bool scale){
 int[] result=new int[width*height];
 for(int y=0;y<height;y++)for(int x=0;x<width;x++){
 int sx=scale?(2*x+1)*w0/(2*width):x+w0/2-width/2;
 int sy=scale?(2*y+1)*h0/(2*height):y+h0/2-height/2;
 if(sx>=0&&sy>=0&&sx<w0&&sy<h0)result[x+width*y]=old[sx+w0*sy];}
 return result;
 }
 void CanvasDialog(int[] pixels){
 var o=c.Canvas.Copy();
 var dialog=new Window{Title=L("Crosshair Mira • Настройки холста","Crosshair Mira • Canvas settings"),Owner=w,Width=530,Height=540,ResizeMode=ResizeMode.NoResize,WindowStartupLocation=WindowStartupLocation.CenterOwner,Background=w.Background,Foreground=w.Foreground,FontFamily=w.FontFamily,FontSize=14,ShowInTaskbar=false};
 dialog.Resources[typeof(Button)]=w.FindResource(typeof(Button));
 var layout=new StackPanel{Margin=new Thickness(22,16,22,12)};dialog.Content=layout;
 layout.Children.Add(new TextBlock{Text=L("Настройки холста","Canvas settings"),FontSize=22,FontWeight=FontWeights.SemiBold});
 Func<StackPanel> line=()=>{var row=new StackPanel{Orientation=Orientation.Horizontal,Margin=new Thickness(0,10,0,0),Height=34};layout.Children.Add(row);return row;};
 Func<int,TextBox> input=v=>new TextBox{Text=v.ToString(),MaxLength=4,Width=72,VerticalContentAlignment=VerticalAlignment.Center,TextAlignment=TextAlignment.Center,Background=B("#21252C"),Foreground=Brushes.White,CaretBrush=Brushes.White,BorderBrush=B("#454B57"),Margin=new Thickness(7,0,14,0)};
 var width=input(o.Width);var height=input(o.Height);
 var dimensions=line();dimensions.Children.Add(Label(L("Ширина","Width")));dimensions.Children.Add(width);dimensions.Children.Add(Label(L("Высота","Height")));dimensions.Children.Add(height);var range=Label("");dimensions.Children.Add(range);
 var presets=line();
 var hugeRow=line();var huge=Make("",delegate{});hugeRow.Children.Add(huge);
 var limitNote=Label(L("   До 1024 × 1024 пикселей","   Up to 1024 × 1024 pixels"));hugeRow.Children.Add(limitNote);
 Action sizes=delegate{
 Mark(huge,o.Huge);huge.Content=o.Huge?L("Огромный холст   •   Вкл","Large canvas   •   On"):L("Огромный холст   •   Выкл","Large canvas   •   Off");
 range.Text=o.Huge?"8–1024 px":"8–256 px";
 presets.Children.Clear();
 foreach(int n in o.Huge?new[]{256,512,768,1024}:new[]{17,33,65,129,256}){
 int v=n;var btn=Make(v+" × "+v,delegate{width.Text=height.Text=v.ToString();});btn.Width=o.Huge?111:88;presets.Children.Add(btn);}
 };
 huge.Click+=delegate{o.Huge=!o.Huge;sizes();
 if(!o.Huge){int a,b;if(int.TryParse(width.Text,out a)&&a>256)width.Text="256";if(int.TryParse(height.Text,out b)&&b>256)height.Text="256";}
 };sizes();
 var method=line();bool resize=false;
 var center=Make(L("Оставить по центру","Keep centered"),delegate{});var stretch=Make(L("Масштабировать","Scale to fit"),delegate{});method.Children.Add(center);method.Children.Add(stretch);Mark(center,true);
 var note=Label("");note.Height=44;note.Margin=new Thickness(2,4,0,2);layout.Children.Add(note);
 Action message=delegate{note.Text=resize?L("Рисунок заполнит новый холст. Если пропорции изменятся, рисунок растянется.","The drawing will fill the new canvas. Changing the aspect ratio will stretch it."):L("Размер штрихов сохранится. При уменьшении холста края рисунка могут обрезаться.","Brush strokes keep their size. A smaller canvas may crop the edges.");};message();
 center.Click+=delegate{resize=false;Mark(center,true);Mark(stretch,false);message();};
 stretch.Click+=delegate{resize=true;Mark(center,false);Mark(stretch,true);message();};
 var back=line();back.Children.Add(Label(L("Фон   ","Background   ")));
 Action refresh=null;
 foreach(string s in new[]{L("Шахматный","Checks"),L("Тёмный","Dark"),L("Светлый","Light"),L("Серый","Gray")}){int n=back.Children.Count-1;back.Children.Add(Make(s,delegate{o.Background=n;refresh();}));}
 var options=line();var grid=Make(L("Пиксельная сетка","Pixel grid"),delegate{o.Grid=!o.Grid;refresh();});
 var axes=Make(L("Оси центра","Center guides"),delegate{o.Axes=!o.Axes;refresh();});options.Children.Add(grid);options.Children.Add(axes);
 refresh=delegate{Mark(grid,o.Grid);Mark(axes,o.Axes);for(int i=1;i<back.Children.Count;i++)Mark((Button)back.Children[i],o.Background==i-1);};refresh();
 var hint=Label(L("Фон, сетка и оси видны только в редакторе. Сетка появляется при размере ячейки от 4 пикселей.","The background, grid and guides appear only in the editor. The grid appears at 4 pixels per cell or larger."));hint.Margin=new Thickness(2,10,0,6);layout.Children.Add(hint);
 var footer=line();footer.HorizontalAlignment=HorizontalAlignment.Right;footer.Children.Add(Make(L("Отмена","Cancel"),delegate{dialog.Close();}));
 var apply=Make(L("Применить","Apply"),delegate{
 int width1,height1,limit=o.Huge?1024:256;
 if(!int.TryParse(width.Text,out width1)||!int.TryParse(height.Text,out height1)||width1<8||height1<8||width1>limit||height1>limit){
 MessageBox.Show(dialog,L("Укажите ширину и высоту от 8 до ","Enter a width and height between 8 and ")+limit+L(" пикселей."," pixels."));return;}
 if(o.Width!=width1||o.Height!=height1){
 Remember();
 if(c.Drawing!=null){
 var data=ResizePixels(pixels,o.Width,o.Height,width1,height1,resize);
 c.Drawing=Sight.Encode(BitmapSource.Create(width1,height1,96,96,PixelFormats.Bgra32,null,data,width1*4));}
 o.Width=width1;o.Height=height1;}
 c.Canvas=o;dialog.DialogResult=true;});
 Mark(apply,true);footer.Children.Add(apply);if(dialog.ShowDialog()==true){Details();Changed();Save();}
 }
 static Brush Checker(){
 var tiles=new DrawingGroup();
 using(var d=tiles.Open()){
 d.DrawRectangle(B("#2C3440"),null,new Rect(0,0,40,40));var dark=B("#242B35");
 d.DrawRectangle(dark,null,new Rect(0,0,20,20));d.DrawRectangle(dark,null,new Rect(20,20,20,20));}
 return new DrawingBrush(tiles){TileMode=TileMode.Tile,ViewportUnits=BrushMappingMode.Absolute,Viewport=new Rect(0,0,40,40)};
 }
 void Paint(StackPanel p){
 var o=c.Canvas;var prior=Sight.Decode(c.Drawing);
 int W=o.Width=Clamp(prior==null?o.Width:prior.PixelWidth,8,1024);
 int H=o.Height=Clamp(prior==null?o.Height:prior.PixelHeight,8,1024);
 o.Background=Clamp(o.Background,0,3);if(W>256||H>256)o.Huge=true;o.Zoom=Clamp(o.Zoom,1,o.Huge?32:8);
 var pixels=new int[W*H];
 if(prior!=null&&prior.PixelWidth==W&&prior.PixelHeight==H)new FormatConvertedBitmap(prior,PixelFormats.Bgra32,null,0).CopyPixels(pixels,W*4,0);
 var buf=new WriteableBitmap(W,H,96,96,PixelFormats.Bgra32,null);
 var board=new Grid{UseLayoutRounding=false,Background=o.Background==0?Checker():B(new[]{"","#111318","#F4F6F9","#878C94"}[o.Background]),Cursor=Cursors.Cross,ClipToBounds=true};
 var img=new System.Windows.Controls.Image{Source=buf,Stretch=Stretch.Fill,IsHitTestVisible=false};
 RenderOptions.SetBitmapScalingMode(img,BitmapScalingMode.NearestNeighbor);board.Children.Add(img);
 var viewport=new Canvas{Width=260,Height=260,ClipToBounds=true,Background=B("#101216")};viewport.Children.Add(board);
 var box=new StackPanel{Orientation=Orientation.Horizontal,HorizontalAlignment=HorizontalAlignment.Center};p.Children.Add(box);box.Children.Add(viewport);
 var tools=new StackPanel{Width=159,Margin=new Thickness(18,0,0,0)};box.Children.Add(tools);
 var bar=new StackPanel{Orientation=Orientation.Horizontal,HorizontalAlignment=HorizontalAlignment.Center,Margin=new Thickness(0,10,0,0),Height=33};p.Children.Add(bar);
 var settings=Make(L("Холст   ","Canvas   ")+W+" × "+H+"   ⚙",delegate{CanvasDialog(pixels);});Mark(settings,true);settings.Width=182;settings.Padding=new Thickness(3);bar.Children.Add(settings);
 var zoomBtns=new System.Collections.Generic.List<Button>();
 var guides=new System.Windows.Shapes.Path{IsHitTestVisible=false,Stroke=B(o.Background==2?"#55000000":"#55FFFFFF"),StrokeThickness=.6};
 board.Children.Add(guides);
 if(o.Axes){var axis=B(o.Background==2?"#AA007760":"#886EFDD0");board.Children.Add(new Border{Height=1,Background=axis,IsHitTestVisible=false});board.Children.Add(new Border{Width=1,Background=axis,IsHitTestVisible=false});}
 double cell=0;
 Action<double,double> pan=(left,top)=>{
 Canvas.SetLeft(board,board.Width<=260?(260-board.Width)/2:Math.Min(0,Math.Max(260-board.Width,left)));
 Canvas.SetTop(board,board.Height<=260?(260-board.Height)/2:Math.Min(0,Math.Max(260-board.Height,top)));};
 Action<int> zoom=value=>{
 o.Zoom=value;cell=260.0*value/Math.Max(W,H);board.Width=W*cell;board.Height=H*cell;
 pan((260-board.Width)/2,(260-board.Height)/2);
 var lines=new GeometryGroup();
 if(o.Grid&&cell>=4){
 for(int i=1;i<W;i++)lines.Children.Add(new LineGeometry(new Point(cell*i,0),new Point(cell*i,H*cell)));
 for(int i=1;i<H;i++)lines.Children.Add(new LineGeometry(new Point(0,cell*i),new Point(W*cell,cell*i)));}
 lines.Freeze();guides.Data=lines;
 foreach(var b in zoomBtns)Mark(b,(int)b.Tag==value);};
 var magnify=new Slider{Minimum=1,Maximum=o.Huge?32:8,Value=o.Zoom};
 foreach(int n in o.Huge?new[]{1,2,4,8,16,32}:new[]{1,2,4,8}){int v=n;var b=Make(n+"×",delegate{magnify.Value=v;});b.Tag=v;b.Padding=new Thickness(2);b.Width=o.Huge?33:47;zoomBtns.Add(b);bar.Children.Add(b);}
 bar.Children.Add(Number(magnify,"×",2));magnify.ValueChanged+=delegate{zoom((int)magnify.Value);Changed();};zoom(o.Zoom);
 var hint=Label(L("Масштаб холста   ·   Правая кнопка мыши — перемещение","Canvas zoom   ·   Hold the right mouse button to pan"));hint.HorizontalAlignment=HorizontalAlignment.Center;hint.Margin=new Thickness(0,7,0,0);hint.FontSize=12;p.Children.Add(hint);
 Point origin=new Point();double left0=0,top0=0;
 viewport.PreviewMouseRightButtonDown+=(s,e)=>{if(board.IsMouseCaptured)return;origin=e.GetPosition(viewport);left0=Canvas.GetLeft(board);top0=Canvas.GetTop(board);viewport.CaptureMouse();e.Handled=true;};
 viewport.MouseMove+=(s,e)=>{if(viewport.IsMouseCaptured){var delta=e.GetPosition(viewport)-origin;pan(left0+delta.X,top0+delta.Y);}};
 viewport.MouseRightButtonUp+=delegate{if(viewport.IsMouseCaptured)viewport.ReleaseMouseCapture();};
 var pen=Make(L("Кисть","Brush"),delegate{});var rubber=Make(L("Ластик","Eraser"),delegate{});var reflect=Make(L("Симметрия X/Y","X/Y symmetry"),delegate{});
 Mark(pen,!erase);Mark(rubber,erase);Mark(reflect,mirror);pen.Click+=delegate{erase=false;Mark(pen,true);Mark(rubber,false);};rubber.Click+=delegate{erase=true;Mark(rubber,true);Mark(pen,false);};
 reflect.Click+=delegate{mirror=!mirror;Mark(reflect,mirror);};
 Action<bool> update=commit=>{buf.WritePixels(new Int32Rect(0,0,W,H),pixels,W*4,0);if(commit){c.Drawing=Sight.Encode(buf);Changed();}};
 update(false);
 Action snapshot=Remember;
 var undo=Make(L("Отменить","Undo"),delegate{
 if(strokes.Count==0)return;
 var item=strokes[strokes.Count-1];strokes.RemoveAt(strokes.Count-1);
 c.Drawing=item.Item1;o.Width=item.Item2;o.Height=item.Item3;
 if(W!=o.Width||H!=o.Height){Details();Changed();return;}
 Array.Clear(pixels,0,pixels.Length);
 var prev=Sight.Decode(c.Drawing);
 if(prev!=null)new FormatConvertedBitmap(prev,PixelFormats.Bgra32,null,0).CopyPixels(pixels,W*4,0);
 update(false);Changed();});
 var clear=Make(L("Очистить","Clear"),delegate{snapshot();Array.Clear(pixels,0,pixels.Length);update(true);});
 foreach(var b in new[]{pen,rubber,reflect,undo,clear}){b.Margin=new Thickness(0,0,0,6);b.Height=33;tools.Children.Add(b);}
 var slider=new Slider{Minimum=1,Maximum=64,Value=brushSize,Focusable=false};
 var size=new DockPanel();size.Children.Add(Label(L("Кисть","Brush")));var brushField=Number(slider,"px",2);brushField.HorizontalAlignment=HorizontalAlignment.Right;size.Children.Add(brushField);
 tools.Children.Add(size);slider.ValueChanged+=delegate{brushSize=(int)slider.Value;};tools.Children.Add(slider);
  int lastX=0,lastY=0;
 Action<int,int> dab=(x,y)=>{
 int color=erase?0:unchecked((int)0xff000000)|Convert.ToInt32(c.Color.Substring(1),16);
 int radius=brushSize/2,lower=radius+1-brushSize;
 double offset=brushSize%2==0?.5:0;
 for(int i=lower;i<=radius;i++)for(int j=lower;j<=radius;j++){
 if((i-offset)*(i-offset)+(j-offset)*(j-offset)>brushSize*brushSize*.25)continue;
 int xx=x+i,yy=y+j;if(xx<0||xx>=W||yy<0||yy>=H)continue;
 pixels[xx+W*yy]=color;
 if(mirror){pixels[W-1-xx+W*yy]=color;pixels[xx+W*(H-1-yy)]=color;pixels[W-1-xx+W*(H-1-yy)]=color;}}
 };
 bool down=false,drag=false;
 Point anchor=new Point();
 Action finish=delegate{
 if(!down)return;
 down=false;drag=false;
 c.Drawing=Sight.Encode(buf);
 preview.Live=sight.Live=null;Changed();
 };
 Action<Point,bool> stroke=(pos,first)=>{
 if(first){
 finish();snapshot();down=true;anchor=pos;
 }else{
 if(!down)return;
 if(!drag&&Math.Abs(pos.X-anchor.X)<4&&Math.Abs(pos.Y-anchor.Y)<4)return;
 drag=true;
 }
 int x=Clamp((int)(pos.X/cell),0,W-1),y=Clamp((int)(pos.Y/cell),0,H-1);
 if(first){lastX=x;lastY=y;}else if(lastX==x&&lastY==y)return;
 int steps=Math.Max(1,Math.Max(Math.Abs(lastX-x),Math.Abs(lastY-y)));
 for(int i=0;i<=steps;i++)dab(lastX+(x-lastX)*i/steps,lastY+(y-lastY)*i/steps);
 int radius=brushSize/2;
 int l=Math.Max(0,Math.Min(lastX,x)-radius),r=Math.Min(W-1,Math.Max(lastX,x)+radius);
 int t=Math.Max(0,Math.Min(lastY,y)-radius),b=Math.Min(H-1,Math.Max(lastY,y)+radius);
 int rw=r-l+1,rh=b-t+1;
 Action<int,int> flush=(sx,sy)=>buf.WritePixels(new Int32Rect(sx,sy,rw,rh),pixels,W*4,sx,sy);
 flush(l,t);if(mirror){flush(W-1-r,t);flush(l,H-1-b);flush(W-1-r,H-1-b);}
 lastX=x;lastY=y;
 if(first){preview.Live=sight.Live=buf;preview.InvalidateVisual();sight.InvalidateVisual();}
 };
 board.MouseLeftButtonDown+=(s,e)=>{
 if(viewport.IsMouseCaptured||e.LeftButton!=MouseButtonState.Pressed)return;
 if(board.CaptureMouse()){stroke(e.GetPosition(board),true);e.Handled=true;}};
 board.MouseMove+=(s,e)=>{
 if(!down||!board.IsMouseCaptured)return;
 if(e.LeftButton!=MouseButtonState.Pressed){board.ReleaseMouseCapture();return;}
 stroke(e.GetPosition(board),false);};
 board.LostMouseCapture+=delegate{finish();};
 board.MouseLeftButtonUp+=delegate{if(board.IsMouseCaptured)board.ReleaseMouseCapture();finish();};
 }
 [DllImport("user32.dll")]static extern int SetWindowRgn(IntPtr window,IntPtr region,bool repaint);
 [DllImport("gdi32.dll")]static extern IntPtr CreateRectRgn(int x1,int y1,int x2,int y2);
 [DllImport("gdi32.dll")]static extern bool DeleteObject(IntPtr obj);
 static Action Fade(Window main,Window dialog){
 
 var transform=PresentationSource.FromVisual(main).CompositionTarget.TransformToDevice;
 double dpi=transform.M11;
 var pane=new Canvas{Opacity=.30,IsHitTestVisible=false};
 var windows=new[]{main,dialog};
 var hidden=new System.Collections.Generic.List<IntPtr>();
 int minX=int.MaxValue,minY=int.MaxValue,maxX=int.MinValue,maxY=int.MinValue;
 foreach(var window in windows){
 var pt=window.PointToScreen(new Point());
 int x=(int)Math.Round(pt.X),y=(int)Math.Round(pt.Y);
 int width=(int)Math.Ceiling(window.ActualWidth*dpi),height=(int)Math.Ceiling(window.ActualHeight*dpi);
 var bitmap=new RenderTargetBitmap(width,height,96*dpi,96*dpi,PixelFormats.Pbgra32);
 bitmap.Render(window);bitmap.Freeze();
 var snap=new System.Windows.Controls.Image{Source=bitmap,Width=width/dpi,Height=height/dpi};
 Canvas.SetLeft(snap,x/dpi);Canvas.SetTop(snap,y/dpi);pane.Children.Add(snap);
 minX=Math.Min(minX,x);minY=Math.Min(minY,y);maxX=Math.Max(maxX,x+width);maxY=Math.Max(maxY,y+height);
 }
 foreach(UIElement el in pane.Children){Canvas.SetLeft(el,Canvas.GetLeft(el)-minX/dpi);Canvas.SetTop(el,Canvas.GetTop(el)-minY/dpi);}
 var ghost=new Window{Owner=dialog,ShowActivated=false,ShowInTaskbar=false,WindowStyle=WindowStyle.None,ResizeMode=ResizeMode.NoResize,AllowsTransparency=true,Background=Brushes.Transparent,Content=pane,Width=(maxX-minX)/dpi,Height=(maxY-minY)/dpi,Left=minX/dpi,Top=minY/dpi};
 var gh=new WindowInteropHelper(ghost).EnsureHandle();
 SetWindowLong(gh,-20,GetWindowLong(gh,-20)|0x080000A0);
 Action restore=delegate{
 foreach(var h in hidden)SetWindowRgn(h,IntPtr.Zero,true);
 ghost.Close();};
 try{
 ghost.Show();SetWindowPos(gh,IntPtr.Zero,minX,minY,maxX-minX,maxY-minY,20);
 foreach(var window in windows){
 var h=new WindowInteropHelper(window).Handle;
 var region=CreateRectRgn(0,0,0,0);
 if(region!=IntPtr.Zero){if(SetWindowRgn(h,region,true)!=0)hidden.Add(h);else DeleteObject(region);}
 }
 return restore;
 }catch{restore();throw;}
 }
 int Extent(){
 if(c.Mode>=2){
 double angle=c.Mode==3?c.ArtAngle*Math.PI/180:0;
 return Math.Max(96,(int)Math.Ceiling(c.ArtSize*(Math.Abs(Math.Cos(angle))+Math.Abs(Math.Sin(angle)))/2)+3);}
 return Math.Max(96,(int)Math.Ceiling((c.Mode==1?96:78)*c.Scale/100.0)+3);
 }
 bool placing;
 void DragSight(Window dialog){
 int startX=c.X,startY=c.Y;
 var a=F.Screen.AllScreens[c.Monitor].Bounds;
 var grip=new Window{Title=L("Перемещение прицела","Move crosshair"),Owner=dialog,ShowInTaskbar=false,WindowStyle=WindowStyle.None,AllowsTransparency=true,Background=B("#01000000"),ResizeMode=ResizeMode.NoResize,Topmost=true,Width=60,Height=60,Cursor=Cursors.SizeAll,WindowStartupLocation=WindowStartupLocation.Manual};
 var ring=new System.Windows.Shapes.Ellipse{Stroke=B("#5EF2BA"),StrokeThickness=2,Fill=B("#015EF2BA"),Margin=new Thickness(3),Effect=new System.Windows.Media.Effects.DropShadowEffect{BlurRadius=4,ShadowDepth=0,Opacity=.9}};
 grip.Content=ring;
 var handle=new WindowInteropHelper(grip).EnsureHandle();
 int side=(int)Math.Round(60*HwndSource.FromHwnd(handle).CompositionTarget.TransformToDevice.M11/2)*2;
 Action place=delegate{
 c.X=Clamp(c.X,-a.Width/2,(a.Width-1)/2);c.Y=Clamp(c.Y,-a.Height/2,(a.Height-1)/2);
 int x=a.Left+a.Width/2+c.X,y=a.Top+a.Height/2+c.Y;
 SetWindowPos(oh,new IntPtr(-1),x-Extent(),y-Extent(),0,0,17);
 SetWindowPos(handle,new IntPtr(-1),x-side/2,y-side/2,side,side,16);
 };
 bool dragging=false,closing=false;
 System.Drawing.Point origin=new System.Drawing.Point();
 Action<bool> end=commit=>{
 if(closing)return;closing=true;dragging=false;
 if(grip.IsMouseCaptured)grip.ReleaseMouseCapture();
 grip.DialogResult=commit;};
 Action<System.Drawing.Point> move=pt=>{c.X=startX+pt.X-origin.X;c.Y=startY+pt.Y-origin.Y;place();};
 grip.Loaded+=delegate{place();grip.Activate();};
 grip.MouseLeftButtonDown+=(s,e)=>{origin=F.Cursor.Position;dragging=grip.CaptureMouse();if(dragging){ring.Opacity=.32;grip.Cursor=Cursors.None;}};
 grip.MouseMove+=(s,e)=>{if(dragging&&e.LeftButton==MouseButtonState.Pressed)move(F.Cursor.Position);};
 grip.MouseLeftButtonUp+=delegate{if(dragging){move(F.Cursor.Position);end(true);}};
 grip.MouseRightButtonDown+=delegate{end(false);};
 grip.PreviewKeyDown+=(s,e)=>{if(e.Key==Key.Escape)end(false);};
 grip.LostMouseCapture+=delegate{if(dragging)end(false);};
 grip.Closing+=delegate{closing=true;dragging=false;};
 grip.Deactivated+=delegate{if(!closing&&grip.IsVisible)end(false);};
 bool applied=false;placing=true;
 Action restore=delegate{};
 try{restore=Fade(w,dialog);
 if(!overlay.IsVisible)overlay.Show();
 place();applied=grip.ShowDialog()==true;
 }finally{
 restore();placing=false;
 if(!applied){c.X=startX;c.Y=startY;}
 if(!c.Visible)overlay.Hide();Position();
 }
 }
 void Placement(){
 var a=F.Screen.AllScreens[c.Monitor].Bounds;
 int oldX=c.X,oldY=c.Y;
 var dialog=new Window{Title=L("Crosshair Mira • Положение","Crosshair Mira • Position"),Owner=w,Width=678,Height=594,ResizeMode=ResizeMode.NoResize,WindowStartupLocation=WindowStartupLocation.CenterOwner,Background=w.Background,Foreground=w.Foreground,FontFamily=w.FontFamily,FontSize=14,ShowInTaskbar=false};
 dialog.Resources[typeof(Button)]=w.FindResource(typeof(Button));
 var layout=new StackPanel{Margin=new Thickness(22)};dialog.Content=layout;
 layout.Children.Add(new TextBlock{Text=L("Положение прицела","Crosshair position"),FontSize=21,FontWeight=FontWeights.SemiBold});
 layout.Children.Add(Label(L("Нажмите или потяните мышью внутри поля. Смещения указаны от центра в пикселях.","Click or drag inside the display. Offsets are measured in pixels from the center.")));
 double k=Math.Min(606.0/a.Width,320.0/a.Height);
 var area=new Grid{Height=342};layout.Children.Add(area);
 var field=new Canvas{Width=k*a.Width,Height=k*a.Height,Background=B("#202D35"),Cursor=Cursors.Cross,ClipToBounds=true};area.Children.Add(field);
 for(int i=1;i<10;i++){
 var b=B(i==5?"#557887":"#293D46");
 var vert=new Border{Width=1,Height=field.Height,Background=b};Canvas.SetLeft(vert,i*field.Width/10);field.Children.Add(vert);
 var horiz=new Border{Height=1,Width=field.Width,Background=b};Canvas.SetTop(horiz,i*field.Height/10);field.Children.Add(horiz);}
 var marker=new System.Windows.Shapes.Ellipse{Width=18,Height=18,Stroke=B("#5EF2BA"),StrokeThickness=2,Fill=B("#445EF2BA")};field.Children.Add(marker);
 var inputs=new StackPanel{Orientation=Orientation.Horizontal,HorizontalAlignment=HorizontalAlignment.Center,Height=34};layout.Children.Add(inputs);
 Func<TextBox> input=()=>new TextBox{Width=92,Background=B("#252931"),Foreground=Brushes.White,CaretBrush=Brushes.White,BorderBrush=B("#454B57"),VerticalContentAlignment=VerticalAlignment.Center,TextAlignment=TextAlignment.Center,Margin=new Thickness(10,0,22,0),MaxLength=7};
 var x=input();var y=input();inputs.Children.Add(Label("X"));inputs.Children.Add(x);inputs.Children.Add(Label("Y"));inputs.Children.Add(y);
 bool busy=false;
 Action<bool> refresh=sync=>{
 Position();busy=true;
 if(sync){x.Text=c.X.ToString();y.Text=c.Y.ToString();}
 busy=false;
 Canvas.SetLeft(marker,field.Width/2+k*c.X-9);Canvas.SetTop(marker,field.Height/2+k*c.Y-9);};
 Func<bool> read=()=>{int dx,dy;
 if(!int.TryParse(x.Text,out dx)||!int.TryParse(y.Text,out dy)||dx< -a.Width/2||dx>(a.Width-1)/2||dy< -a.Height/2||dy>(a.Height-1)/2)return false;
 c.X=dx;c.Y=dy;refresh(false);return true;};
 x.TextChanged+=delegate{if(!busy)read();};y.TextChanged+=delegate{if(!busy)read();};
 Action<Point> move=pt=>{c.X=(int)Math.Round((pt.X-field.Width/2)/k);c.Y=(int)Math.Round((pt.Y-field.Height/2)/k);refresh(true);};
 field.MouseLeftButtonDown+=(s,e)=>{field.CaptureMouse();move(e.GetPosition(field));};
 field.MouseMove+=(s,e)=>{if(field.IsMouseCaptured)move(e.GetPosition(field));};
 field.MouseLeftButtonUp+=delegate{field.ReleaseMouseCapture();};
 inputs.Children.Add(Make(L("Вернуть в центр","Recenter"),delegate{c.X=c.Y=0;refresh(true);}));
 var footer=new StackPanel{Orientation=Orientation.Horizontal,HorizontalAlignment=HorizontalAlignment.Right,Margin=new Thickness(0,22,0,0)};
 layout.Children.Add(footer);
 var drag=Make(L("Перетащить на экране","Drag on screen"),delegate{DragSight(dialog);refresh(true);});
 drag.Margin=new Thickness(0,0,90,0);drag.Foreground=B("#5EF2BA");drag.ToolTip=L("Зажмите прицел и перетащите. Esc — отмена.","Drag the crosshair. Press Esc to cancel.");
 footer.Children.Add(drag);footer.Children.Add(Make(L("Отмена","Cancel"),delegate{dialog.Close();}));
 var apply=Make(L("Применить","Apply"),delegate{if(read())dialog.DialogResult=true;else MessageBox.Show(dialog,L("Введите целые значения в пределах монитора.","Enter whole numbers within the display bounds."));});Mark(apply,true);footer.Children.Add(apply);
 var instruction=Label(L("На экране тяните за прицел в мятном круге. Esc — отмена перемещения.","Drag the crosshair inside the mint circle. Press Esc to cancel."));
 instruction.Margin=new Thickness(0,10,0,0);instruction.FontSize=12;layout.Children.Add(instruction);
 refresh(true);if(dialog.ShowDialog()!=true){c.X=oldX;c.Y=oldY;}Changed();
 }

 void Build(){
 pixelSlider=null;pixelText=null;
 var modes=Get<Panel>("modes");modes.Children.Clear();
 foreach(string label in new[]{L("Простой","Simple"),L("Расширенный","Advanced"),L("Рисунок","Draw"),L("Картинка","Image")}){
 int index=modes.Children.Count;var b=Make(label,delegate{c.Mode=index;page=0;Build();});
 b.Padding=new Thickness(2);Mark(b,c.Mode==index);modes.Children.Add(b);}
 Get<FrameworkElement>("colors").Visibility=c.Mode==3?Visibility.Collapsed:Visibility.Visible;
 Get<FrameworkElement>("tabs").Visibility=c.Mode>=2?Visibility.Collapsed:Visibility.Visible;
 Get<ScrollViewer>("detailScroll").ScrollToTop();
 var p=PanelOf("global");p.Children.Clear();
 Row(p,L("Непрозрачность","Opacity"),"Alpha",0,100," %");if(c.Mode<2){Row(p,L("Размер","Size"),"Scale",1,1," px");Row(p,L("Обводка","Outline"),"Outline",0,5," px");}
 else{Row(p,L("Размер","Size"),"ArtSize",4,1024," px");if(c.Mode==3)Row(p,L("Поворот","Rotation"),"ArtAngle",0,360,"°");}
 Details();Palette();Scene();Position();Changed();}

 bool Register(int mods,int vk){
 if(hot!=0&&mods==c.Mods&&vk==c.Vk)return true;
 int id=hot==1?2:1;
 if(!RegisterHotKey(hwnd,id,mods|0x4000,vk))return false;
 if(hot!=0)UnregisterHotKey(hwnd,hot);
 hot=id;c.Mods=mods;c.Vk=vk;return true;}
 void Hint(string message=null){
 capture=false;Mark(Btn("bind"),false);
 Btn("bind").Content=hot==0?L("Назначить сочетание","Set shortcut"):((c.Mods&2)>0?"Ctrl + ":"")+((c.Mods&1)>0?"Alt + ":"")+((c.Mods&4)>0?"Shift + ":"")+KeyInterop.KeyFromVirtualKey(c.Vk).ToString();
 Get<TextBlock>("keys").Text=message??L("Скрыть / показать прицел   ·   Нажмите для замены","Toggle crosshair   ·   Click the shortcut to change it");}
 void KeyDown(object sender,KeyEventArgs e){
 if(!capture)return;e.Handled=true;
 Key k=e.Key==Key.System?e.SystemKey:e.Key;
 if(k==Key.Escape){Hint();return;}
 int m=(int)Keyboard.Modifiers;
 if(k==Key.LeftCtrl||k==Key.RightCtrl||k==Key.LeftAlt||k==Key.RightAlt||k==Key.LeftShift||k==Key.RightShift)return;
 if((m<1 && (k<Key.F1||k>Key.F24))||m>7){Get<TextBlock>("keys").Text=L("Добавьте Ctrl, Alt или Shift","Add Ctrl, Alt or Shift");return;}
 if(!Register(m,KeyInterop.VirtualKeyFromKey(k)))Hint(L("Сочетание недоступно. Выберите другое.","Shortcut unavailable. Choose another one."));
 else{Hint();Save();}}
 IntPtr Hook(IntPtr h,int msg,IntPtr wp,IntPtr lp,ref bool handled){
 if(msg==0x312&&wp.ToInt32()==hot){handled=true;if(!capture&&!placing){c.Visible=!c.Visible;Changed();}}
 if(msg==126)w.Dispatcher.BeginInvoke(new Action(Position));return IntPtr.Zero;}
 static string PresetTitle(int i){return new[]{L("Крест","Cross"),L("Точка","Dot"),L("Мишень","Target"),L("Т-образный","T shape"),L("Диагональ","Diagonal"),L("Оптика","Scope")}[i];}
 void Localize(){
 Btn("saveAs").Content=L("+   Сохранить пресет","+   Save preset");
 Get<TextBlock>("previewTitle").Text=L("ПРЕДПРОСМОТР","PREVIEW");
 Get<TextBlock>("shapesTitle").Text=L("Готовые формы","Quick shapes");
 Get<TextBlock>("screenTitle").Text=L("Экран и положение","Display and position");
 Btn("place").Content=L("Положение","Position");
 Btn("picker").ToolTip=L("Выбрать произвольный цвет","Choose a custom color");
 Btn("reset").Content=L("Сбросить настройки","Reset settings");
 Btn("gear").ToolTip=L("Настройки приложения","App settings");
 System.Windows.Automation.AutomationProperties.SetName(Btn("gear"),(string)Btn("gear").ToolTip);
 var icons=Get<Panel>("presets");
 for(int i=0;i<icons.Children.Count;i++)((Button)icons.Children[i]).ToolTip=PresetTitle(i);
 }
 void Run(string[] args){
 var app=new Application{ShutdownMode=ShutdownMode.OnExplicitShutdown};
 var asm=Assembly.GetExecutingAssembly();
 try{Migrate();using(var f=File.OpenRead(file))c=(Config)xml.Deserialize(f);}catch{}
 using(var stream=asm.GetManifestResourceStream("ui"))w=(Window)System.Windows.Markup.XamlReader.Load(stream);
 app.MainWindow=w;
 w.Icon=BitmapFrame.Create(asm.GetManifestResourceStream("icon"));Get<System.Windows.Controls.Image>("logo").Source=w.Icon;
 bool automatic=Array.IndexOf(args,"--startup")>=0;
 if(automatic){
 english=c.English;manualVisibility=c.Visible;
 c.Visible=Array.IndexOf(args,"--hidden")<0;
 w.WindowState=WindowState.Minimized;
 }else if(!ChooseLanguage()){app.Shutdown();return;}
 app.ShutdownMode=ShutdownMode.OnMainWindowClose;
 Localize();
 Btn("gear").Click+=delegate{View(currentView==4?0:4);};
 var area=SystemParameters.WorkArea;w.Width=Math.Min(area.Width,w.Width);w.Height=Math.Min(area.Height,w.Height);
 hwnd=new WindowInteropHelper(w).EnsureHandle();HwndSource.FromHwnd(hwnd).AddHook(Hook);
 preview=new Sight{grid=true,ClipToBounds=true};Get<Grid>("preview").Children.Add(preview);
 sight=new Sight{zoom=1};
 overlay=new Window{WindowStyle=WindowStyle.None,AllowsTransparency=true,Background=Brushes.Transparent,ShowInTaskbar=false,ShowActivated=false,Topmost=true,ResizeMode=ResizeMode.NoResize,Width=384,Height=384,Content=sight,IsHitTestVisible=false};
 oh=new WindowInteropHelper(overlay).EnsureHandle();
 SetWindowLong(oh,-20,GetWindowLong(oh,-20)|0x080000A0);
 sight.zoom=HwndSource.FromHwnd(oh).CompositionTarget.TransformFromDevice.M11;
 timer.Interval=TimeSpan.FromMilliseconds(350);timer.Tick+=delegate{Save();};
 View(0);Btn("saveAs").Click+=delegate{OpenLibrary();};Btn("place").Click+=delegate{if(capture)Hint();Placement();}; Btn("power").Click+=delegate{c.Visible=!c.Visible;Changed();};
 Btn("back").Click+=delegate{c.Background=(c.Background+1)%3;Scene();Changed();};
 Btn("picker").Click+=delegate{using(var dlg=new F.ColorDialog{FullOpen=true,Color=System.Drawing.ColorTranslator.FromHtml(c.Color)}){
 if(dlg.ShowDialog()==F.DialogResult.OK){c.Color=String.Format("#{0:X2}{1:X2}{2:X2}",dlg.Color.R,dlg.Color.G,dlg.Color.B);Palette();Changed();}}};
 Btn("monitor").Click+=delegate{
 var menu=new ContextMenu();foreach(var s in F.Screen.AllScreens){int n=menu.Items.Count;
 var item=new MenuItem{Header=(n+1)+"    "+s.Bounds.Width+" × "+s.Bounds.Height+(s.Primary?L("    Основной","    Primary"):""),IsChecked=n==c.Monitor};
 item.Click+=delegate{c.Monitor=n;Position();Changed();};menu.Items.Add(item);}
 menu.PlacementTarget=Btn("monitor");menu.Placement=System.Windows.Controls.Primitives.PlacementMode.Bottom;menu.IsOpen=true;};
 for(int i=0;i<6;i++){int n=i;
 var b=Make(new Sight{c=Preset(i),Width=42,Height=42,zoom=1},delegate{
 var a=Preset(n);a.X=c.X;a.Y=c.Y;a.Canvas=c.Canvas;a.Drawing=c.Drawing;a.Picture=c.Picture;a.Monitor=c.Monitor;a.Color=c.Color;a.Alpha=c.Alpha;a.Zoom=c.Zoom;a.Visible=c.Visible;a.Background=c.Background;a.Mods=c.Mods;a.Vk=c.Vk;c=a;page=n==1?1:n==2?2:0;Build();});
 b.Template=(ControlTemplate)w.FindResource("presetTile");b.Padding=new Thickness(0);b.ToolTip=PresetTitle(i);Get<Panel>("presets").Children.Add(b);}
 Btn("reset").Click+=delegate{if(capture)Hint();c=new Config{X=c.X,Y=c.Y,Canvas=c.Canvas,Drawing=c.Drawing,Picture=c.Picture,Monitor=c.Monitor,Mods=c.Mods,Vk=c.Vk,Visible=c.Visible};page=0;Build();};
 Btn("bind").Click+=delegate{if(capture){Hint();return;}capture=true;Mark(Btn("bind"),true);Btn("bind").Content=L("Нажмите сочетание…","Press shortcut…");Get<TextBlock>("keys").Text=L("Модификатор + клавиша или F1–F24   ·   Esc для отмены","Modifier + key or F1–F24   ·   Esc to cancel");};
 w.PreviewMouseDown+=delegate{
 var input=Keyboard.FocusedElement as TextBox;
 if(input!=null&&Object.Equals(input.Tag,"number")&&!input.IsMouseOver)Keyboard.ClearFocus();};
 w.PreviewKeyDown+=KeyDown;w.Deactivated+=delegate{if(capture)Hint();};
 Hint(Register(c.Mods,c.Vk)?null:L("Сочетание занято. Выберите другое.","Shortcut in use. Choose another one."));
 w.Closed+=delegate{if(hot!=0)UnregisterHotKey(hwnd,hot);Save();overlay.Close();};
 Build();
 app.Run(w);
 }
 [STAThread]static void Main(string[] args){
 SetProcessDPIAware();
 bool first;using(var mutex=new System.Threading.Mutex(true,"Local\\MiraCrosshairApp",out first)){
 if(!first){if(Array.IndexOf(args,"--startup")>=0)return;MessageBox.Show("Crosshair Mira is already running. Open it from the taskbar.\nCrosshair Mira уже запущена. Откройте её на панели задач.","Crosshair Mira");return;}
 try{new Mira().Run(args);}catch(Exception ex){MessageBox.Show(ex.Message,"Crosshair Mira");}}}
}




