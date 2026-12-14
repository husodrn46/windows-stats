# Windows Stats

[English](README.md) · **Türkçe**

**[Windows x64 için son sürümü indir](https://github.com/husodrn46/windows-stats/releases/latest)** · [Kurulum adımları](#kurulum)

Windows 10 ve Windows 11 için görev çubuğunda çalışan, hafif ve gizlilik dostu bir sistem izleme
uygulaması. macOS'taki [Stats](https://github.com/exelban/stats) uygulamasından esinlenmiştir ve
[winstats](https://github.com/mgvs/winstats) (Oleksandr Zhabotynskyi, MIT) temel alınarak
geliştirilmiştir.

<p align="center"><img src="docs/images/windows-stats.png" width="600" alt="Görev çubuğunda Windows Stats: küçük bir analog cihaz gibi görünen CPU ayrıntı paneli ve altında, LCD camın üstünde canlı CPU, RAM, ağ ve disk göstergelerinin yanında yürüyen Tuş"></p>

- **Görev çubuğunun içinde** çalışan şerit: CPU (çekirdek başına çubuklar, P/E çekirdek ayrımı,
  geçmiş grafiği), GPU, RAM, disk, ağ, pil ve sıcaklık widget'ları; CPU, RAM ve GPU için halka
  göstergeler. Windows görev çubuğuna gömmeye izin vermezse aynı yerde **yüzen** şerit olarak
  çalışır.
- **Kendine özgü görünüm**: şerit, paneller, Ayarlar ve bildirim kartları küçük bir analog cihaz
  gibi görünür: noktalı rakamlarla koyu LCD cam, fiziksel tuşlar ve LED'ler; açık ve koyu temada.
  LCD vurgu renginde (varsayılan turuncu) yanar.
- **Tuş** (isteğe bağlı): şeritte işlemci yükü arttıkça hızlanan, bilgisayar boştayken uyuyan,
  işlemci sıcaklık uyarısında ısınan ve internet gidince bağlantısını kaybeden küçük bir maskot.
  Üstüne tıklayınca CPU paneli açılır. Ayarlar > Widget'lar.
- Widget'a tıklayınca **ayrıntılı panel**: geçmiş grafikleri, en çok kaynak kullanan işlemler (ekran kartını kullanan programlar ve video bellekleri dahil),
  çekirdekler ve frekanslar, bellek modülleri, fiziksel diskler (SSD/HDD, sıcaklık), sürücüler, ağ
  bağdaştırıcıları (Wi-Fi ağı, IP, MAC, hız), pil, sensörler.
- **Ayarlar penceresi** (sağ tık > Ayarlar…): widget seçimi ve sıralaması, renkler, tema
  (sistem/koyu/açık), yazı ve grafik boyutları, grafik biçimi (noktalı ya da alan), güncelleme aralığı (0,5 / 1 / 2 / 5 sn), konum,
  Windows ile başlatma, eşik bildirimleri, sensörler, gizlilik.
- **Bluetooth aksesuar pilleri**: Windows'un pil yüzdesini bildirdiği bağlı Bluetooth cihazlar Pil
  panelinde görünür; Ayarlar > Widget'lar'dan en fazla ikisini şeride sabitleyebilirsiniz. Üretici
  yazılımı ve USB alıcıları desteklenmez. [Kapsam ve sınırlar](docs/accessory-batteries.md).
- **Bildirimler**: örneğin "İşlemci kullanımı 60 sn boyunca %90 üzerinde kalırsa uyar".
  Ölçülemeyen değerler hiçbir zaman bildirim üretmez. İşlemci ve bellek uyarıları en çok kullanan
  programın adını yazar; karttaki düğme ilgili paneli açar, program oradan kapatılabilir. İsteğe
  bağlı kurallar, bir program mikrofonu ya da kamerayı belirlediğiniz süreden uzun kullanırsa ve bir
  programın belleği saatler boyunca sürekli büyürse (sonunda bilgisayarı kilitleyen yavaş sızıntı) ve
  yerel bir sürücü dolmak üzereyse (Google Drive gibi bulut sürücüleri sayılmaz) uyarır. Yenilik
  getiren bir güncellemeden sonra bunu bir kez bir kartla söyler.
- **Beklenmedik yeniden başlatmalar**: Windows düzgün kapanmadan yeniden başladığında (mavi ekran,
  elektrik kesintisi, donma) bir kart ne zaman olduğunu, mavi ekranın durdurma kodunu ve son 30 günde
  kaç kez olduğunu söyler; düğmesi Windows Güvenilirlik İzleyicisi'ni açar. Kayıt İşlemci panelinde
  durur. Windows'un kendi olay günlüğünden okunur; varsayılan olarak açık, Ayarlar > Bildirimler'den kapatılır.
- **Son 24 saat**: dakikada bir işlemci, bellek, ekran kartı, ağ ve disk ortalamaları (ve en yüksek
  sıcaklıklar) ayarların yanındaki günlük bir CSV dosyasına yazılır, 7 gün tutulur; paneller şimdi ile son
  24 saat arasında geçiş yapar, en yüksek değeri saatiyle gösterir. Ayarlar > Gizlilik'ten kapatılır, klasör oradan açılır.
- **İnternet kesintileri**: ağ paneli internete şu an çıkılıp çıkılamadığını ve bugünün ve son haftanın
  kesintilerini gösterir; bilgi Windows'un kendi bağlantı denetiminden gelir (Windows Stats bunun için hiçbir
  şey göndermez). İsteğe bağlı bir kural, internet belirlediğiniz süreden uzun yoksa uyarır.
- **Yerel yapay zekâ oturumları** (isteğe bağlı, ilk seferde sorulur): Ollama, llama.cpp, KoboldCpp
  ya da LocalAI ile bir model çalışırken Windows Stats en yüksek işlemci, ekran kartı, video belleği,
  bellek ve sıcaklık değerlerini not eder, bitince özet gösterir ve oturumları Ayarlar > Yapay zekâ'da
  saklar.
- **Yapay zekâ uygulamaları için (MCP):** LM Studio, Claude Desktop, VS Code ve diğer MCP istemcileri
  bu bilgisayarın yükünü ve yapay zekâ oturumlarını salt okunur olarak okuyabilir; yerel modellerle de.
  Ayrıntılar: [docs/mcp.md](docs/mcp.md).
- Tamamen **Türkçe** arayüz (Windows dili Türkçe ise otomatik), Türkçe birimler (KB/sn, 1,5 GB).
- **32 dil**: Türkçe ve İngilizceye ek olarak winstats'tan gelen 27 dil ile Korece, Endonezce ve
  Vietnamca. Windows'un görüntü dili kendiliğinden seçilir. Türkçe ve İngilizce dışındaki çeviriler
  makine çevirisidir ve henüz anadili konuşan biri tarafından gözden geçirilmedi; düzeltmelere açığız.

## Ekran görüntüleri

Görüntüler, ayrı ayar klasörü kullanan Windows test örneğinde uygulamanın kendi tuvalinden
alındı; arayüz Türkçe, tema koyu. Ayrıntı panellerindeki süreç adları, IP/MAC adresleri,
bağdaştırıcı bilgileri ve sürücü etiketleri gizlendi; kapatılan alanlar `[gizlendi]` olarak işaretlendi.

**Görev çubuğu şeridi**

![LCD camın üstünde Windows Stats şeridi: Tuş, ardından noktalı grafiklerle CPU, bellek, ağ ve disk etkinliği](docs/images/strip.png)

**Grafik biçimi: Alan** (Ayarlar > Görünüm) seçildiğinde geçmiş grafikleri nokta yerine dolgulu çizgi olur:

![Geçmiş grafikleri dolgulu çizgiyle çizilmiş aynı şerit](docs/images/strip-area.png)

| İşlemci | Bellek |
|---|---|
| ![İşlemci paneli, süreç adları gizlendi](docs/images/popup-cpu.png) | ![Bellek paneli, süreç adları gizlendi](docs/images/popup-mem.png) |
| **Ağ** | **Disk** |
| ![Ağ paneli, adresler ve bağdaştırıcı bilgileri gizlendi](docs/images/popup-net.png) | ![Disk paneli, süreç adları ve sürücü etiketleri gizlendi](docs/images/popup-disk.png) |

**Genel ayarlar**

![Genel ayarlar](docs/images/settings-0.png)

<details>
<summary>Diğer ayar sayfaları</summary>

**Görünüm**

![Görünüm ayarları](docs/images/settings-1.png)

**Widget'lar**

![Widget ayarları](docs/images/settings-2.png)

**Sensörler**

![Gelişmiş sensörlerin kapalı olduğu sensör ayarları](docs/images/settings-3.png)

**Bildirimler**

![Bildirim ayarları: mikrofon, kamera, bellek şişmesi, boş disk alanı ve internet kesintisi kuralları](docs/images/settings-4.png)

**Yapay zekâ**

![Yapay zekâ ayarları: henüz sorulmamış yerel yapay zekâ oturumları ve MCP kurulumu](docs/images/settings-5.png)

**Gizlilik**

![Gecikme ölçümünün ve güncelleme denetiminin kapalı olduğu gizlilik ayarları](docs/images/settings-6.png)

**Hakkında**

![Windows Stats hakkında](docs/images/settings-7.png)

</details>

Sensör ayrıntı panelinin görüntüsü yok: bu test örneğinde sıcaklık verisi alınamadığı için sensör
widget'ı görünmedi. Yukarıdaki sensör ayarları sayfası mevcut seçenekleri gösteriyor.
Bu görüntüleri yeniden hazırlamak için [çekim rehberine](docs/screenshots.md) bakabilirsiniz.

## Kurulum

### WinGet

```powershell
winget install --id husodrn46.WindowsStats -e --source winget
```

Paket bulunamazsa `winget source update` komutunu çalıştırıp tekrar deneyin.
WinGet kataloğundaki sürüm, [GitHub’daki son sürümden](https://github.com/husodrn46/windows-stats/releases/latest) geride olabilir.

### Elle kurulum

Yönetici izni gerekmez, yalnızca sizin kullanıcı hesabınıza kurulur.

1. `WindowsStats-<sürüm>-x64.zip` dosyasını bir klasöre açın.
2. `Kur.cmd` dosyasına çift tıklayın. Program `%LOCALAPPDATA%\Programs\Windows Stats` klasörüne
   kopyalanır, Başlat menüsüne eklenir ve isterseniz Windows ile birlikte başlar.
3. **Kaldırma:** Ayarlar > Uygulamalar > Windows Stats > Kaldır. Görev çubuğu eski haline döner;
   ayarlarınızın silinip silinmeyeceği sorulur.

Kurmadan denemek için `WindowsStats.exe` doğrudan da çalıştırılabilir.

## Kullanım

- **Sol tık:** widget'ın ayrıntılı paneli. **Sağ tık:** hızlı ayar menüsü (en üstte *Ayarlar…*).
- **Sürükle-bırak:** widget'ları şerit üzerinde sürükleyerek sıralayın.
- **Çift tık:** Görev Yöneticisi.
- Windows 11'de şerit, görev listesinin düğmelerine binmez. Seçilen tarafta yer yoksa diğer
  tarafa geçer, orada da yetmezse sondaki widget'lar yer açılana kadar gizlenir.

## Sensörler

| Değer | Kaynak | Yönetici izni / sürücü |
|---|---|---|
| Disk sıcaklığı, SSD/HDD | Windows depolama sorgusu | Gerekmez |
| GPU sıcaklığı, fan | Ekran kartı sürücüsü (Görev Yöneticisi'nin kaynağı) | Gerekmez (harici GPU'larda) |
| GPU saat hızı, voltaj, ek değerler | LibreHardwareMonitor yardımcısı | Gerekmez |
| İşlemci sıcaklığı, güç, fanlar, anakart voltajları | LibreHardwareMonitor + PawnIO sürücüsü | **Yönetici izni gerekir; bu imzasız sürümde etkin değil** |

Gelişmiş sensörler varsayılan olarak kapalıdır (**Ayarlar > Sensörler**). Açıldığında ayrı bir
süreç olan `sensors\WindowsStats.Sensors.exe` kullanıcı yetkileriyle çalışır (yaklaşık 80–100 MB
bellek). Windows Stats **hiçbir sürücüyü kendisi kurmaz**. **Yönetici olarak çalıştırma güvenlik
nedeniyle kapalıdır:** imzasız yardımcı dosya kullanıcı tarafından değiştirilebilen bir klasörde
bulunduğu için yükseltilmiş yetkiyle başlatılması güvenli değildir. PawnIO'yu
[resmî sitesinden](https://pawnio.eu) ayrıca kurmuş olsanız bile işlemci sıcaklığı ve yalnızca
PawnIO ile okunabilen bazı değerler kullanılamayabilir. Desteklenmeyen sensörler sahte değer
yerine **"Bu cihazda kullanılamıyor"** olarak görünür.

## Gizlilik ve güvenlik

- Telemetri ve analitik **yoktur**. Uygulama ağ portu açmaz ve internet bağlantısı gerektirmez.
- **Güncellemeler isteğe bağlıdır.** Ayarlar > Hakkında > Güncellemeleri denetle, GitHub'a son
  sürümü yalnızca siz tıkladığınızda sorar. Windows Stats ilk açılışta, kendiliğinden denetleyip
  denetlemeyeceğini bir kez sorar (günde en fazla bir kez); cevabı istediğiniz zaman Ayarlar >
  Gizlilik'ten değiştirebilirsiniz. Denetim, api.github.com'a tek bir HTTPS isteğidir: GitHub IP
  adresinizi ve Windows Stats sürümünü görür, başka hiçbir şey gönderilmez. Güncellemeyi kurmak,
  sürüm arşivini GitHub'dan indirir, GitHub'ın bildirdiği boyut ve SHA-256 özetiyle eşleşmesini
  ister ve yönetici izni olmadan kullanıcıya ait kurulumu değiştirir; yeni sürüm açılmazsa
  çalışan sürüm yerinde kalır. Sürümler imzasız olduğundan bu, arşivi sürümler sayfasından elle
  indirmekle aynı güvencedir.
- İsteğe bağlı güncelleme denetimleri ve indirmelerin yanı sıra ağ panelinde isteğe bağlı gecikme
  ölçümü de vardır. Varsayılan olarak kapalıdır ve ağ paneli açıkken yalnızca seçtiğiniz adrese ICMP gönderir. Ana bilgisayar adı girilirse DNS
  çözümlemesi gerekebilir. TCP'ye geçmez, bağdaştırıcı DNS sunucularını veya ağ geçitlerini
  alternatif hedef olarak yoklamaz. ICMP engellenirse gecikme ölçümü kullanılamaz.
- **Mikrofon ve kamera uyarıları varsayılan olarak kapalıdır.** Açılırsa Windows Stats birkaç saniyede
  bir, hangi programın bir mikrofonda açık kayıt akışı olduğuna (Windows'un ses oturumları) ve
  Windows'un kendi gizlilik sayfası için tuttuğu kullanım kayıtlarına (hangi program kamerayı ne
  zamandan beri kullanıyor) bakar. Dinlemez: hiçbir ses ya da görüntü okunmaz, kaydedilmez,
  saklanmaz, gönderilmez.
- **Yerel yapay zekâ oturumları da isteğe bağlıdır.** Bir model ilk kez çalıştığında Windows Stats bu
  oturumları takip edip etmeyeceğini sorar; cevap Ayarlar > Yapay zekâ'dan değiştirilir. Modeli fark
  etmek için üç saniyede bir çalışan programların adlarına yalnızca bu bilgisayarda bakar. Model adını
  göstermek için çalışma zamanına kendi yerel adresinden sorar (`127.0.0.1`, örneğin Ollama'nın 11434
  portu); hiçbir şey bilgisayardan çıkmaz. Oturumlar ayarların yanındaki `ai-sessions.jsonl` dosyasında
  tutulur ve Ayarlar > Yapay zekâ'dan silinebilir.
- **MCP** yalnızca bir yapay zekâ uygulaması `WindowsStats.exe --mcp` ile başlattığında çalışır; boru
  üzerinden konuşur, port açmaz ve salt okunurdur. Çalışan programların adlarını yalnızca
  `top_processes` aracı verir; bulut modelinde yapay zekâ uygulaması bu adları o servise gönderir.
- Yönetici izni istemez (`asInvoker`). Yalnızca kullanıcıya ait anahtarları (`HKCU`) kullanır.
- Ölçümler ayrı bir iş parçacığında yapılır; görev çubuğuna gömülü pencere hiçbir zaman ölçüm
  beklemez. Böylece Explorer'ın donması önlenir. Explorer yeniden başlarsa şerit kendini yeniden
  bağlar.
- Ayarlar `%APPDATA%\WindowsStats\config.toml` dosyasında, günlük ise `WindowsStats.log`
  dosyasında tutulur.

## Derleme

Yönetici izni gerektirmeyen, proje içi bir araç zinciri kullanılır (`.toolchain`, git'e dahil
değildir):

- Rust 1.99, `x86_64-pc-windows-gnu`: `rustup-init.exe -y --no-modify-path --default-host x86_64-pc-windows-gnu`
  ile `RUSTUP_HOME`/`CARGO_HOME` değişkenleri `.toolchain\rustup` ve `.toolchain\cargo` gösterecek
  şekilde kurulur.
- [llvm-mingw](https://github.com/mstorsjo/llvm-mingw): yalnızca simge ve manifest için `windres`.
  `.toolchain\llvm-mingw` klasörüne açılır.
- .NET SDK 8+ (yalnızca isteğe bağlı sensör yardımcısı için).

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build.ps1 -Test
```

Çıktı: `target\release\WindowsStats.exe` ve `dist\WindowsStats-<sürüm>-x64.zip` (uygulama,
sensör yardımcısı, lisanslar, `Kur.cmd`).

## Komut satırı

```
WindowsStats.exe                   başlat
WindowsStats.exe --settings        ayarlar penceresini aç
WindowsStats.exe --install         kullanıcıya özel kur (--quiet: soru sormadan)
WindowsStats.exe --uninstall       kaldır (--quiet: soru sormadan, ayarlar korunur)
WindowsStats.exe --quit            çalışan uygulamayı temiz biçimde kapat
WindowsStats.exe --dump 10 1000    10 ölçümü JSON satırları olarak yazdır
WindowsStats.exe --taskbar-items   görev çubuğu öğelerini listele (tanı)
WindowsStats.exe --check-update    GitHub'a yeni sürüm var mı diye sor
WindowsStats.exe --mcp             yapay zekâ uygulamaları için salt okunur MCP sunucusu (docs/mcp.md)
WindowsStats.exe --version
```

## Testler

Windows derlemesi, birim testleri, CLI CPU/bellek kontrolü ve isteğe bağlı sensör yardımcısının derlemesi GitHub Actions üzerinde çalışır. [CI kapsamı ve sınırlamaları](docs/ci.md) fiziksel donanım ve görev çubuğu testlerinden ayrıdır.


```powershell
cargo test --release                                                   # birim testleri
powershell -ExecutionPolicy Bypass -File scripts\compare-taskmgr.ps1   # Görev Yöneticisi sayaçlarıyla karşılaştırma
```

`tools\uitest` arayüz testleri için ekran yakalama ve fare yardımcısıdır (dağıtıma dahil değildir).

## SSS ve bilinen sınırlamalar

**SmartScreen veya antivirüs neden uyarı veriyor?** Uygulama şu an kod imzalı değil. SmartScreen tanınmayan yayıncı uyarısı verebilir; antivirüsler yeni bir sürümü sezgisel olarak işaretleyebilir. Yalnızca bu deponun Releases sayfasından indirin. İşaretlenen dosyayı inceleme için ilgili üreticiye gönderin; korumayı kapatmayın ve her uyarının yanlış pozitif olduğunu varsaymayın.

**CPU sıcaklığı neden görünmüyor?** Gelişmiş CPU sensörleri için isteğe bağlı LibreHardwareMonitor yardımcısı ve ayrıca kurulmuş PawnIO sürücüsü gerekir. Ayarlar > Sensörler bölümünden yardımcıyı açın. Güvenlik nedeniyle bu imzasız sürüm yönetici modunu desteklemez. Windows Stats kendiliğinden sürücü kurmaz. Donanım desteği değişir; okunamayan değerler kullanılamıyor olarak gösterilir.

**Şerit her monitörde gösterilebilir mi?** Şerit şu an yalnızca ana monitörün görev çubuğunda görünür. Birden fazla monitörde şerit desteklenmiyor.

**Şerit neden yüzüyor veya bazı bileşenler gizleniyor?** Windows görev çubuğuna gömmeye izin vermediğinde aynı bölgede yüzen moda geçer. Windows 11'de görev düğmelerini kapatmamak için taraf değiştirebilir veya sondaki bileşenleri gizleyebilir. Tam ekran uygulamalarda gizlenir.

**Sorunları nereye bildirebilirim?** Windows sürümü/derlemesi, uygulama sürümü ve tekrar etme adımlarıyla bir issue açın. `%APPDATA%\WindowsStats\WindowsStats.log` dosyasını eklemeden önce kişisel bilgileri temizleyin.

## Kod imzalama politikası

Sürümler şu an imzasızdır. Planlanan onay süreci ve gizlilik ilkeleri [Code signing policy](CODE_SIGNING.md) belgesinde yer alır; imzalama henüz etkin değildir.

## Teşekkürler

Windows Stats başkalarının emeği üzerine kuruldu. Teşekkürler:

- **[Oleksandr Zhabotynskyi](https://github.com/mgvs)**, **[winstats](https://github.com/mgvs/winstats)**
  için (MIT). Windows Stats onun bir çatalıdır: görev çubuğuna gömme, ölçüm toplayıcıları,
  paneller, menü ve çeviriler oradan başladı.
- **[Serhiy Mytrovtsiy](https://github.com/exelban)**, **[Stats](https://github.com/exelban/stats)**
  için (MIT). Sade menü çubuğu widget'ları ve panelleri bu projenin görünüm ve davranışına örnek oldu
  (kodu kullanılmadı).
- **[LibreHardwareMonitor](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor) katkıcıları**,
  isteğe bağlı sensör yardımcısının dayandığı kütüphane için (MPL-2.0); DiskInfoToolkit,
  RAMSPDToolkit ve BlackSharp için **[Blacktempel](https://github.com/Blacktempel)**.
- **[namazso](https://github.com/namazso)**, eski ve güvenlik açığı bulunan WinRing0 sürücüsüne gerek
  bırakmadan işlemci sıcaklığını okunabilir kılan **[PawnIO](https://pawnio.eu)** ve PawnIO.Modules için.
- **James F. Bellinger**, [HidSharp](https://www.zer7.com/software/hidsharp) için (Apache-2.0).
- **Microsoft ve [windows-rs](https://github.com/microsoft/windows-rs) katkıcıları**, Windows API'sinin
  Rust bağlamaları için; .NET kütüphaneleri için **.NET Foundation**.
- **[serde](https://serde.rs) ve [toml](https://github.com/toml-rs/toml) geliştiricileri**,
  **[winresource](https://github.com/BenjaminRi/winresource)**,
  [llvm-mingw](https://github.com/mstorsjo/llvm-mingw) için **Martin Storsjö** ve **Rust projesi**.

## Lisans

MIT. Ayrıntılar ve kullanılan açık kaynak bileşenler: [LICENSE](LICENSE),
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md), `licenses\`.
