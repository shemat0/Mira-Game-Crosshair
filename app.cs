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
public class Config { public Config Copy(){return (Config)MemberwiseClone();}
 public int Length=10,Gap=4,Width=2,Angle=0,Diameter=4,Radius=14,Rim=2,Alpha=100,Scale=100,Outline=1,Monitor=0,Background=0,Zoom=4;
 public bool Lines=true,Dot=false,Ring=false,Round=false,Top=true,Visible=true;
 public string Color="#5EF2BA";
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
 double k=zoom*c.Scale/100.0;
 d.PushTransform(new ScaleTransform(k,k));
 d.PushTransform(new RotateTransform(c.Angle));
 d.PushOpacity(c.Alpha/100.0);
 for(int i=c.Outline>0?1:0;i>=0;i--){
 Brush b=i==1?Brushes.Black:B(c.Color); double o=i*c.Outline;
 if(c.Ring){double half=c.Rim/2.0+o;if(half>=c.Radius)d.DrawEllipse(b,null,new Point(),c.Radius+half,c.Radius+half);else d.DrawEllipse(null,new Pen(b,2*half),new Point(),c.Radius,c.Radius);}
 if(c.Lines)for(int j=0;j<(c.Top?4:3);j++){
 d.PushTransform(new RotateTransform(90*j));
 double h=c.Width/2.0+o, r=c.Round?h:0;
 d.DrawRoundedRectangle(b,null,new Rect(c.Gap-o,-h,c.Length+2*o,2*h),r,r); d.Pop();}
 if(c.Dot)d.DrawEllipse(b,null,new Point(),c.Diameter/2.0+o,c.Diameter/2.0+o);
 }
 d.Pop();d.Pop();d.Pop();d.Pop();
 }
}
class Mira {
 [DllImport("user32.dll")]static extern bool SetProcessDPIAware();
 [DllImport("user32.dll")]static extern int GetWindowLong(IntPtr h,int n);
 [DllImport("user32.dll")]static extern int SetWindowLong(IntPtr h,int n,int v);
 [DllImport("user32.dll")]static extern bool SetWindowPos(IntPtr h,IntPtr z,int x,int y,int w,int a,int flags);
 [DllImport("user32.dll")]static extern bool RegisterHotKey(IntPtr h,int id,int mods,int key);
 [DllImport("user32.dll")]static extern bool UnregisterHotKey(IntPtr h,int id);
 Window w,overlay; IntPtr hwnd,oh; Config c=new Config(); Sight preview,sight;
 int page,hot; bool capture; DispatcherTimer timer=new DispatcherTimer();
 static string file=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"MiraCrosshair","config.xml");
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
 try{Directory.CreateDirectory(Path.GetDirectoryName(file));using(var f=File.Create(file+".tmp"))xml.Serialize(f,c);
 if(File.Exists(file))File.Replace(file+".tmp",file,null);else File.Move(file+".tmp",file);}
 catch{Get<TextBlock>("keys").Text="Не удалось сохранить настройки";}}
 void Changed(){
 preview.c=sight.c=c;preview.zoom=c.Zoom;preview.InvalidateVisual();sight.InvalidateVisual();
 Btn("power").Content=c.Visible?"●   Прицел включён":"○   Прицел выключен";Mark(Btn("power"),c.Visible);
 if(c.Visible){if(!overlay.IsVisible)overlay.Show();Position();}else overlay.Hide();
 timer.Stop();timer.Start();}
 void Position(){
 var screens=F.Screen.AllScreens;
 if(c.Monitor<0||c.Monitor>=screens.Length)c.Monitor=0;
 var s=screens[c.Monitor];var a=s.Bounds;
 Btn("monitor").Content=(c.Monitor+1)+(s.Primary?"  •  Основной":"  •  Экран")+"   "+a.Width+" × "+a.Height+"   ▾";
 int width=384+(a.Width%2),height=384+(a.Height%2);
 SetWindowPos(oh,new IntPtr(-1),a.Left+(a.Width-width)/2,a.Top+(a.Height-height)/2,width,height,16);
 }
 void Row(StackPanel p,string name,string field,int min,int max,string suffix){
 var f=typeof(Config).GetField(field);
 DockPanel line=new DockPanel{Height=37};p.Children.Add(line);
 line.Children.Add(new TextBlock{Text=name,Width=134,VerticalAlignment=VerticalAlignment.Center});
 var value=new TextBlock{Text=f.GetValue(c)+suffix,VerticalAlignment=VerticalAlignment.Center,TextAlignment=TextAlignment.Right,Width=65,Foreground=B("#C6CEDB")};
 DockPanel.SetDock(value,Dock.Right);line.Children.Add(value);
 var slider=new Slider{Minimum=min,Maximum=max,Value=(int)f.GetValue(c),Focusable=false,VerticalAlignment=VerticalAlignment.Center};
 slider.ValueChanged+=delegate{int v=(int)slider.Value;f.SetValue(c,v);value.Text=v+suffix;Changed();};line.Children.Add(slider);
 }
 void Toggle(StackPanel p,string name,string field){
 var f=typeof(Config).GetField(field);
 var row=new DockPanel{Height=37};p.Children.Add(row);
 row.Children.Add(new TextBlock{Text=name,VerticalAlignment=VerticalAlignment.Center});
 bool on=(bool)f.GetValue(c);
 var b=Make(on?"Вкл":"Выкл",delegate{f.SetValue(c,!on);Details();Changed();});
 b.HorizontalAlignment=HorizontalAlignment.Right;b.VerticalAlignment=VerticalAlignment.Center;b.Width=72;b.Padding=new Thickness(6,2,6,3);Mark(b,on);row.Children.Add(b);}
 void Details(){
 var tabs=Get<Panel>("tabs");tabs.Children.Clear();
 foreach(var title in new[]{"Линии","Точка","Кольцо"}){
 int index=tabs.Children.Count;var b=Make(title,delegate{page=index;Details();});Mark(b,page==index);tabs.Children.Add(b);}
 var p=PanelOf("details");p.Children.Clear();
 if(page==0){
 Toggle(p,"Показывать линии","Lines");Row(p,"Длина","Length",1,40," px");Row(p,"Толщина","Width",1,16," px");Row(p,"Зазор","Gap",0,30," px");Row(p,"Поворот","Angle",0,180,"°");
 var row=new StackPanel{Orientation=Orientation.Horizontal,Height=34};p.Children.Add(row);
 var top=Make("Верхняя линия",delegate{c.Top=!c.Top;Details();Changed();});Mark(top,c.Top);row.Children.Add(top);
 var round=Make("Скругление",delegate{c.Round=!c.Round;Details();Changed();});Mark(round,c.Round);row.Children.Add(round);
 }else if(page==1){Toggle(p,"Показывать точку","Dot");Row(p,"Диаметр","Diameter",1,36," px");}
 else{Toggle(p,"Показывать кольцо","Ring");Row(p,"Радиус","Radius",2,60," px");Row(p,"Толщина","Rim",1,14," px");}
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
 Btn("back").Content=new[]{"Сетка","Светлый","Тёмный"}[c.Background]+"  ↻";
 var p=PanelOf("zooms");p.Children.Clear();
 foreach(int n in new[]{1,2,4,8}){int z=n;var b=Make(n+"×",delegate{c.Zoom=z;Scene();Changed();});Mark(b,c.Zoom==n);p.Children.Add(b);}}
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
 if(name.Length==0||name.Length>36)throw new ArgumentException("Введите название от 1 до 36 символов.");
 if(library.Items.Exists(e=>e!=replace&&String.Equals(name,e.Name,StringComparison.OrdinalIgnoreCase)))
 throw new ArgumentException("Такое имя уже есть. Выберите другое или нажмите «Обновить».");
 var next=new Library();next.Items.AddRange(library.Items);
 var item=new Entry{Name=name,Style=c.Copy()};
 if(replace==null)next.Items.Insert(0,item);else next.Items[next.Items.IndexOf(replace)]=item;
 Commit(next);
 }
 void DeleteEntry(Entry entry){
 var next=new Library();next.Items.AddRange(library.Items);next.Items.Remove(entry);Commit(next);
 }
 void ApplyEntry(Entry entry){
 var a=entry.Style.Copy();
 a.Visible=c.Visible;a.Monitor=c.Monitor;a.Background=c.Background;a.Zoom=c.Zoom;a.Mods=c.Mods;a.Vk=c.Vk;
 c=a;page=a.Lines?0:a.Ring?2:1;Build();Save();
 }
 void OpenLibrary(){
 try{LoadLibrary();}catch{MessageBox.Show(w,"Не удалось открыть файл пресетов. Файл оставлен без изменений.","Mira");return;}
 var dialog=new Window{Title="Mira • Мои пресеты",Owner=w,Width=598,Height=452,ResizeMode=ResizeMode.NoResize,WindowStartupLocation=WindowStartupLocation.CenterOwner,Background=w.Background,Foreground=w.Foreground,FontFamily=w.FontFamily,FontSize=14,ShowInTaskbar=false};
 dialog.Resources[typeof(Button)]=w.FindResource(typeof(Button));
 var layout=new DockPanel{Margin=new Thickness(20)};dialog.Content=layout;
 var header=new StackPanel();DockPanel.SetDock(header,Dock.Top);layout.Children.Add(header);
 header.Children.Add(new TextBlock{Text="Мои пресеты",FontSize=22,FontWeight=FontWeights.SemiBold});
 header.Children.Add(new TextBlock{Text="Сохранить текущий прицел",Foreground=B("#A2A9B6"),Margin=new Thickness(0,14,0,7)});
 var input=new DockPanel{Height=36};header.Children.Add(input);
 var name=new TextBox{MaxLength=36,Background=B("#21252C"),Foreground=Brushes.White,CaretBrush=Brushes.White,BorderBrush=B("#454B57"),Padding=new Thickness(9,0,9,0),VerticalContentAlignment=VerticalAlignment.Center};
 var note=new TextBlock{FontSize=13,Margin=new Thickness(0,7,0,10),TextWrapping=TextWrapping.Wrap};header.Children.Add(note);
 var list=new StackPanel();
 var scroll=new ScrollViewer{Content=list,VerticalScrollBarVisibility=ScrollBarVisibility.Auto,HorizontalScrollBarVisibility=ScrollBarVisibility.Disabled};layout.Children.Add(scroll);
 Action refresh=null;
 Action<Action,string> perform=(act,msg)=>{
 try{act();refresh();note.Foreground=B("#5EF2BA");note.Text=msg;}
 catch(Exception ex){note.Foreground=B("#FF9196");note.Text=ex is ArgumentException?ex.Message:"Не удалось записать файл пресетов.";}};
 var save=Make("+  Сохранить",delegate{perform(delegate{Store(name.Text,null);name.Clear();scroll.ScrollToTop();},"Пресет сохранён");});
 Mark(save,true);save.Margin=new Thickness(10,0,0,0);DockPanel.SetDock(save,Dock.Right);input.Children.Add(save);input.Children.Add(name);
 refresh=delegate{
 list.Children.Clear();
 if(library.Items.Count==0)list.Children.Add(new TextBlock{Text="Здесь появятся сохранённые прицелы",HorizontalAlignment=HorizontalAlignment.Center,Margin=new Thickness(0,64,0,0),Foreground=B("#A2A9B6")});
 foreach(var item in library.Items){
 Entry e=item;
 var row=new DockPanel{Height=48};
 list.Children.Add(new Border{Background=B("#191C22"),CornerRadius=new CornerRadius(8),Margin=new Thickness(0,0,3,7),Padding=new Thickness(7),Child=row});
 var icon=new Sight{c=e.Style,Width=48,Height=48,ClipToBounds=true,zoom=Math.Min(1.4,2100.0/(e.Style.Scale*(Math.Max(e.Style.Lines?e.Style.Length+e.Style.Gap:0,Math.Max(e.Style.Ring?e.Style.Radius+e.Style.Rim:0,e.Style.Dot?e.Style.Diameter/2:0))+e.Style.Outline+1)))};
 row.Children.Add(icon);
 var actions=new StackPanel{Orientation=Orientation.Horizontal,VerticalAlignment=VerticalAlignment.Center};DockPanel.SetDock(actions,Dock.Right);row.Children.Add(actions);
 var apply=Make("Применить",delegate{ApplyEntry(e);dialog.Close();});Mark(apply,true);actions.Children.Add(apply);
 actions.Children.Add(Make("Обновить",delegate{
 if(MessageBox.Show(dialog,"Заменить «"+e.Name+"» текущим прицелом?","Mira",MessageBoxButton.YesNo,MessageBoxImage.Question,MessageBoxResult.No)==MessageBoxResult.Yes)
 perform(delegate{Store(e.Name,e);},"Пресет обновлён");}));
 var remove=Make("Удалить",delegate{
 if(MessageBox.Show(dialog,"Удалить пресет «"+e.Name+"»?","Mira",MessageBoxButton.YesNo,MessageBoxImage.Question,MessageBoxResult.No)==MessageBoxResult.Yes)
 perform(delegate{DeleteEntry(e);},"Пресет удалён");});remove.Foreground=B("#FF9196");actions.Children.Add(remove);
 row.Children.Add(new TextBlock{Text=e.Name,ToolTip=e.Name,Margin=new Thickness(8,0,6,0),VerticalAlignment=VerticalAlignment.Center,TextTrimming=TextTrimming.CharacterEllipsis});
 }};
 refresh();dialog.ContentRendered+=delegate{name.Focus();};dialog.ShowDialog();
 }
 void Build(){
 var p=PanelOf("global");p.Children.Clear();
 Row(p,"Непрозрачность","Alpha",0,100," %");Row(p,"Размер","Scale",25,250," %");Row(p,"Обводка","Outline",0,5," px");
 Details();Palette();Scene();Position();Changed();}

 bool Register(int mods,int vk){
 if(hot!=0&&mods==c.Mods&&vk==c.Vk)return true;
 int id=hot==1?2:1;
 if(!RegisterHotKey(hwnd,id,mods|0x4000,vk))return false;
 if(hot!=0)UnregisterHotKey(hwnd,hot);
 hot=id;c.Mods=mods;c.Vk=vk;return true;}
 void Hint(string message=null){
 capture=false;Mark(Btn("bind"),false);
 Btn("bind").Content=hot==0?"Назначить сочетание":((c.Mods&2)>0?"Ctrl + ":"")+((c.Mods&1)>0?"Alt + ":"")+((c.Mods&4)>0?"Shift + ":"")+KeyInterop.KeyFromVirtualKey(c.Vk).ToString();
 Get<TextBlock>("keys").Text=message??"Скрыть / показать прицел   ·   Нажмите для замены";}
 void KeyDown(object sender,KeyEventArgs e){
 if(!capture)return;e.Handled=true;
 Key k=e.Key==Key.System?e.SystemKey:e.Key;
 if(k==Key.Escape){Hint();return;}
 int m=(int)Keyboard.Modifiers;
 if(k==Key.LeftCtrl||k==Key.RightCtrl||k==Key.LeftAlt||k==Key.RightAlt||k==Key.LeftShift||k==Key.RightShift)return;
 if((m<1 && (k<Key.F1||k>Key.F24))||m>7){Get<TextBlock>("keys").Text="Добавьте Ctrl, Alt или Shift";return;}
 if(!Register(m,KeyInterop.VirtualKeyFromKey(k)))Hint("Сочетание недоступно. Выберите другое.");
 else{Hint();Save();}}
 IntPtr Hook(IntPtr h,int msg,IntPtr wp,IntPtr lp,ref bool handled){
 if(msg==0x312&&wp.ToInt32()==hot){handled=true;if(!capture){c.Visible=!c.Visible;Changed();}}
 if(msg==126)w.Dispatcher.BeginInvoke(new Action(Position));return IntPtr.Zero;}
 void Run(string[] args){
 var app=new Application{ShutdownMode=ShutdownMode.OnMainWindowClose};
 var asm=Assembly.GetExecutingAssembly();
 try{using(var f=File.OpenRead(file))c=(Config)xml.Deserialize(f);}catch{}
 using(var stream=asm.GetManifestResourceStream("ui"))w=(Window)System.Windows.Markup.XamlReader.Load(stream);
 app.MainWindow=w;
 w.Icon=BitmapFrame.Create(asm.GetManifestResourceStream("icon"));Get<System.Windows.Controls.Image>("logo").Source=w.Icon;
 var area=SystemParameters.WorkArea;w.Width=Math.Min(area.Width,w.Width);w.Height=Math.Min(area.Height,w.Height);
 hwnd=new WindowInteropHelper(w).EnsureHandle();HwndSource.FromHwnd(hwnd).AddHook(Hook);
 preview=new Sight{grid=true,ClipToBounds=true};Get<Grid>("preview").Children.Add(preview);
 sight=new Sight{zoom=1};
 overlay=new Window{WindowStyle=WindowStyle.None,AllowsTransparency=true,Background=Brushes.Transparent,ShowInTaskbar=false,ShowActivated=false,Topmost=true,ResizeMode=ResizeMode.NoResize,Width=384,Height=384,Content=sight,IsHitTestVisible=false};
 oh=new WindowInteropHelper(overlay).EnsureHandle();
 SetWindowLong(oh,-20,GetWindowLong(oh,-20)|0x080000A0);
 sight.zoom=HwndSource.FromHwnd(oh).CompositionTarget.TransformFromDevice.M11;
 timer.Interval=TimeSpan.FromMilliseconds(350);timer.Tick+=delegate{Save();};
 Btn("library").Click+=delegate{OpenLibrary();}; Btn("power").Click+=delegate{c.Visible=!c.Visible;Changed();};
 Btn("back").Click+=delegate{c.Background=(c.Background+1)%3;Scene();Changed();};
 Btn("picker").Click+=delegate{using(var dlg=new F.ColorDialog{FullOpen=true,Color=System.Drawing.ColorTranslator.FromHtml(c.Color)}){
 if(dlg.ShowDialog()==F.DialogResult.OK){c.Color=String.Format("#{0:X2}{1:X2}{2:X2}",dlg.Color.R,dlg.Color.G,dlg.Color.B);Palette();Changed();}}};
 Btn("monitor").Click+=delegate{
 var menu=new ContextMenu();foreach(var s in F.Screen.AllScreens){int n=menu.Items.Count;
 var item=new MenuItem{Header=(n+1)+"    "+s.Bounds.Width+" × "+s.Bounds.Height+(s.Primary?"    Основной":""),IsChecked=n==c.Monitor};
 item.Click+=delegate{c.Monitor=n;Position();Changed();};menu.Items.Add(item);}
 menu.PlacementTarget=Btn("monitor");menu.Placement=System.Windows.Controls.Primitives.PlacementMode.Bottom;menu.IsOpen=true;};
 for(int i=0;i<6;i++){int n=i;
 var b=Make(new Sight{c=Preset(i),Width=42,Height=42,zoom=1},delegate{
 var a=Preset(n);a.Monitor=c.Monitor;a.Color=c.Color;a.Alpha=c.Alpha;a.Zoom=c.Zoom;a.Visible=c.Visible;a.Background=c.Background;a.Mods=c.Mods;a.Vk=c.Vk;c=a;page=n==1?1:n==2?2:0;Build();});
 b.Padding=new Thickness(0);b.ToolTip=new[]{"Крест","Точка","Мишень","Т-образный","Диагональ","Оптика"}[i];Get<Panel>("presets").Children.Add(b);}
 Btn("reset").Click+=delegate{c=new Config{Monitor=c.Monitor,Mods=c.Mods,Vk=c.Vk,Visible=c.Visible};page=0;Build();};
 Btn("bind").Click+=delegate{if(capture){Hint();return;}capture=true;Mark(Btn("bind"),true);Btn("bind").Content="Нажмите сочетание…";Get<TextBlock>("keys").Text="Модификатор + клавиша или F1–F24   ·   Esc для отмены";};
 w.PreviewKeyDown+=KeyDown;w.Deactivated+=delegate{if(capture)Hint();};
 Hint(Register(c.Mods,c.Vk)?null:"Сочетание занято. Выберите другое.");
 w.Closed+=delegate{if(hot!=0)UnregisterHotKey(hwnd,hot);Save();overlay.Close();};
 Build();
 app.Run(w);
 }
 [STAThread]static void Main(string[] args){
 SetProcessDPIAware();
 bool first;using(var mutex=new System.Threading.Mutex(true,"Local\\MiraCrosshairApp",out first)){
 if(!first){MessageBox.Show("Mira уже запущена. Откройте её на панели задач.");return;}
 try{new Mira().Run(args);}catch(Exception ex){MessageBox.Show(ex.Message,"Mira");}}}
}



