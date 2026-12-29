// Native UWP activation and XAML shell. The desktop Rust app owns all presets and rendering.
#define NOMINMAX
#include <windows.h>
#include <winrt/Windows.Foundation.h>
#include <winrt/Windows.Foundation.Collections.h>
#include <winrt/Windows.ApplicationModel.Activation.h>
#include <winrt/Windows.UI.Core.h>
#include <winrt/Windows.UI.Xaml.h>
#include <winrt/Windows.UI.Xaml.Controls.h>
#include <winrt/Windows.UI.Xaml.Media.h>
#include <winrt/Windows.UI.Xaml.Media.Imaging.h>
#include <winrt/Windows.UI.Xaml.Controls.Primitives.h>
#include <winrt/Windows.Storage.h>
#include <winrt/Windows.Storage.Streams.h>
#include <winrt/Windows.Graphics.Display.h>
#include <winrt/Microsoft.Gaming.XboxGameBar.h>
#include <string>
using namespace winrt;
using namespace Windows::Foundation;
using namespace Windows::UI::Xaml;
using namespace Windows::UI::Xaml::Controls;
using namespace Windows::UI::Xaml::Media;
using namespace Windows::ApplicationModel::Activation;
using namespace Microsoft::Gaming::XboxGameBar;
using namespace std::chrono_literals;

namespace {
constexpr unsigned capacity = 256 + 1024*1024*4;
struct Channel {
    handle file, mapping;
    LONG* p{};
    ~Channel(){if(p) UnmapViewOfFile(p);}
    bool open(){
        if(p) return true;
        auto path=Windows::Storage::ApplicationData::Current().LocalFolder().Path()+L"\\Mira-v1.bin";
        file.attach(CreateFile2(path.c_str(),GENERIC_READ|GENERIC_WRITE,FILE_SHARE_READ|FILE_SHARE_WRITE,
                                OPEN_ALWAYS,nullptr));
        if(!file) return false;
        mapping.attach(CreateFileMappingFromApp(file.get(),nullptr,PAGE_READWRITE,capacity,nullptr));
        if(!mapping) return false;
        p=static_cast<LONG*>(MapViewOfFileFromApp(mapping.get(),FILE_MAP_WRITE,0,capacity));
        return p!=nullptr;
    }
    LONG get(int n){return InterlockedCompareExchange(p+n,0,0);}
    void set(int n,LONG v){InterlockedExchange(p+n,v);}
};
auto brush(unsigned r,unsigned g,unsigned b){
    return SolidColorBrush(Windows::UI::Color{255,(uint8_t)r,(uint8_t)g,(uint8_t)b});
}
struct MiraApp : ApplicationT<MiraApp> {
    XboxGameBarWidget widget{nullptr};
    DispatcherTimer timer{nullptr};
    Grid root{nullptr};
    StackPanel controls{nullptr};
    TextBlock title{nullptr}, hint{nullptr};
    Button toggle{nullptr},center{nullptr},prev{nullptr},next{nullptr};
    Image image{nullptr};
    Channel io;
    LONG revision{};
    LONG generation{};
    void acknowledge(bool shown,DWORD now){
        if(!io.p || !widget)return;
        // A pinned shell is not evidence that the crosshair has a drawable surface.
        bool drawn=shown && image.ActualWidth()>0 && image.ActualHeight()>0 &&
            image.Source() && image.Opacity()>0 && image.Visibility()==Visibility::Visible;
        // Local diagnostics for distinguishing activation, XAML layout and input failures.
        io.set(49,now);
        io.set(50,(widget.Pinned()?1:0)|(widget.Visible()?2:0)|(previousPinned?4:0)|
                   (ready?8:0)|(drawn?16:0)|(previousThrough?32:0));
        io.set(51,revision);
        io.set(52,static_cast<LONG>(image.ActualWidth()));
        io.set(53,static_cast<LONG>(previousOpacity*100));
        io.set(54,0);
        io.set(6,drawn?generation:0);
        io.set(7,drawn?revision:0);
        io.set(1,drawn?now:0);
    }
    bool ready=false, english=false;
    int side=0;
    bool previousActive=false,previousPinned=false, previousThrough=false, initialized=false;
    double previousScale=0,previousOpacity=-1;
    LONG lastRevision=-1;
    void OnLaunched(LaunchActivatedEventArgs const&){show(nullptr);}
    void OnActivated(IActivatedEventArgs const& a){
        auto args=a.try_as<XboxGameBarWidgetActivatedEventArgs>();
        if(args && args.IsLaunchActivation()) show(args);
    }
    fire_and_forget recenter(){
        auto self=get_strong();
        try {if(widget) co_await widget.CenterWindowAsync();} catch(hresult_error const&){}
    }
    void show(XboxGameBarWidgetActivatedEventArgs const& args){
        initialized=false;revision=0;side=0;
        auto window=Window::Current();
        Frame frame;
        window.Content(frame);
        if(args) widget=XboxGameBarWidget(args,window.CoreWindow(),frame);
        root=Grid();
        frame.Content(root);
        controls=StackPanel();
        controls.HorizontalAlignment(HorizontalAlignment::Center);
        controls.VerticalAlignment(VerticalAlignment::Center);
        controls.Spacing(10);
        root.Children().Append(controls);
        title=TextBlock(); hint=TextBlock();
        for(auto t:{title,hint}){t.HorizontalAlignment(HorizontalAlignment::Center); t.Foreground(brush(222,232,237));}
        title.FontSize(17); title.MaxWidth(310);title.TextTrimming(TextTrimming::CharacterEllipsis);
        hint.FontSize(12); hint.Foreground(brush(165,186,198));
        controls.Children().Append(title);
        image=Image();image.IsHitTestVisible(false);image.Stretch(Stretch::Fill);
        image.HorizontalAlignment(HorizontalAlignment::Center);
        image.VerticalAlignment(VerticalAlignment::Center);
        root.Children().Append(image);
        Grid gap;gap.Height(64);controls.Children().Append(gap);
        StackPanel row;row.Orientation(Orientation::Horizontal);row.Spacing(6);
        row.HorizontalAlignment(HorizontalAlignment::Center);
        controls.Children().Append(row);
        auto button=[&](int cmd,int width){
            Button b; b.Width(width);b.Height(36);
            b.Background(cmd==1?brush(31,67,56):brush(39,46,54));
            b.Foreground(cmd==1?brush(94,242,186):brush(235,240,244));
            b.Click([this,cmd](auto&&,auto&&){
                if(cmd==4){recenter();return;}
                if(ready)InterlockedCompareExchange(io.p+2,cmd,0);
            });
            row.Children().Append(b);return b;
        };
        prev=button(2,42);prev.Content(box_value(L"‹"));
        toggle=button(1,105);
        next=button(3,42);next.Content(box_value(L"›"));
        center=button(4,107);
        controls.Children().Append(hint);
        if(timer)timer.Stop();
        timer=DispatcherTimer();timer.Interval(16ms);
        timer.Tick([this](auto&&,auto&&){tick();});
        timer.Start();
        window.Activate();
        if(widget)recenter();
        tick();
    }
    void tick() noexcept{
        try{
            bool through=widget && widget.ClickThroughEnabled();
            bool pinned=widget && widget.Pinned() &&
                widget.GameBarDisplayMode()==XboxGameBarDisplayMode::PinnedOnly;
            if(!initialized || pinned!=previousPinned){
            root.IsHitTestVisible(!pinned);
            controls.Visibility(pinned?Visibility::Collapsed:Visibility::Visible);
            if(pinned)root.Background(nullptr);else root.Background(brush(16,18,22));
            }
            auto beat=io.open()?static_cast<DWORD>(io.get(0)):0;
            auto now=static_cast<DWORD>(GetTickCount64());
            ready=beat && now-beat<1800;
            if(ready){
                auto seq=io.get(3);
                if(seq && !(seq&1) && seq!=revision){
                    auto n=io.get(4);
                    if(n<0||n>1024)return;
                    auto flags=io.get(5);
                    auto run=io.get(48);
                    // Transient hold actions use the same visibility bit as the desktop.
                    if(!(flags&1))n=0;
                    std::wstring name(reinterpret_cast<wchar_t*>(io.p+8),80);
                    name.resize(wcsnlen(name.c_str(),80));
                    Imaging::WriteableBitmap bitmap{nullptr};
                    if(n){
                        bitmap=Imaging::WriteableBitmap(n,n);
                        memcpy(bitmap.PixelBuffer().data(),io.p+64,n*n*4);
                        bitmap.Invalidate();
                    }
                    if(seq!=io.get(3))return;
                    if(n)image.Source(bitmap);
                    else image.Opacity(0.);
                    generation=run;
                    side=n;english=(flags&2)!=0;
                    title.Text(name.empty()?(english?L"Custom crosshair":L"Свой прицел"):name.c_str());
                    toggle.Content(box_value(hstring((flags&1)?(english?L"Hide":L"Скрыть"):(english?L"Show":L"Показать"))));
                    revision=seq;
                }
            }else if(!initialized || revision){
                title.Text(L"Запустите Mira  /  Start Mira");
                toggle.Content(box_value(L"—"));revision=0;side=0;
            }
            double scale=Windows::Graphics::Display::DisplayInformation::GetForCurrentView().RawPixelsPerViewPixel();
            double extent=side/scale;
            bool fits=extent<=root.ActualHeight() && extent<=root.ActualWidth();
            bool active=pinned && widget.Visible() && ready && fits && revision;

            auto opacity=pinned?widget.RequestedOpacity():1.;
            bool shown=active && side>0 && opacity>0;
            if(initialized&&previousActive==active&&previousThrough==through&&previousPinned==pinned&&lastRevision==revision&&previousScale==scale&&previousOpacity==opacity&&fits){acknowledge(shown,now);return;}
            initialized=true;previousActive=active;previousThrough=through;previousPinned=pinned;lastRevision=revision;previousScale=scale;previousOpacity=opacity;
            // Keep the visual in the layout during holds, even on fully transparent frames.
            if(side){
                image.Width(pinned?extent:std::min(54.,extent*4.));image.Height(image.Width());
            }
            image.Opacity(ready && side && (!pinned || active)?opacity:0.);
            TranslateTransform shift;shift.Y(pinned?0:-26);image.RenderTransform(shift);
            acknowledge(shown,now);
            for(auto b:{prev,next,toggle})b.IsEnabled(ready);
            center.IsEnabled(widget!=nullptr);
            center.Content(box_value(hstring(english?L"Center":L"В центр")));
            hint.Text(!widget?L"Win + G  ·  Widgets  ·  Crosshair Mira":
              !through?(english?L"Win + G: enable click-through":L"Win + G: включите сквозные щелчки"):
              !fits?(english?L"Large preset uses desktop overlay":L"Большой прицел показан через Mira"):
              english?L"‹ ›  Presets   ·   Pin to show in game":L"‹ ›  Пресеты   ·   Закрепите для игры");
        }catch(...){ if(io.p && widget){io.set(1,0);io.set(54,to_hresult().value);} }
    }
};
}
int __stdcall wWinMain(HINSTANCE,HINSTANCE,PWSTR,int){
    try{
    init_apartment(apartment_type::multi_threaded);
    Application::Start([](auto&&){make<MiraApp>();});
    return 0;
    } catch(hresult_error const& e){
        try {
            auto path=Windows::Storage::ApplicationData::Current().LocalFolder().Path()+L"\\startup-error.txt";
            handle f(CreateFile2(path.c_str(),GENERIC_WRITE,FILE_SHARE_READ,CREATE_ALWAYS,nullptr));
            auto msg=std::to_string(e.code().value)+" "+to_string(e.message());
            DWORD n;
            if(f)WriteFile(f.get(),msg.data(),static_cast<DWORD>(msg.size()),&n,nullptr);
        }catch(...){}
        return e.code().value;
    }
}
