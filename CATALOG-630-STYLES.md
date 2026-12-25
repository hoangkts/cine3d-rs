# Danh mục 630 Hiệu ứng Video 3D (`cpp-3d-styles` MIT · Tích hợp trong `cine3d-rs`)

Tổng số: **630 hiệu ứng đánh số (`#001`–`#630`)** thuộc **15 họ phong cách (Family)** + **5 preset DAU** = **635 hiệu ứng** nạp sẵn trong `cine3d.exe` & MCP `cine3d-mcp`.

Tra nhanh trực tiếp bằng MCP (`get_style_recipe` hoặc `search_style_presets`) hoặc CLI:
```powershell
.\target\release\cine3d.exe taxonomy
.\target\release\cine3d.exe show 503
.\target\release\cine3d.exe presets --family Architecture --limit 10
```

## Mục lục 15 Họ Phong cách

| Họ (Family) | Số lượng | Mô tả đặc trưng | Prompt công thức mẫu |
| --- | ---: | --- | --- |
| [Optics](#family-optics) | 78 | Ánh sáng quang học, khúc xạ, lăng kính, caustics hoặc phản chiếu chính xác vật lý. Khuyên dùng Rhai điều biến pha ánh sáng & bloom. | `Dùng phong cách #9 (Cathedral flash glass) thuộc họ Optics: giữ camera Follow, ánh sáng Transmitted, mood Awe` |
| [Cinematography](#family-cinematography) | 67 | Ngôn ngữ điện ảnh cổ điển, góc máy điện ảnh, mặt đường ướt/đêm/ngược sáng, chiều sâu trường ảnh và độ phơi sáng Night Shift. | `Dùng phong cách #11 (Slipstream basalt) thuộc họ Cinematography: giữ camera Follow, ánh sáng Backlit, mood Tense` |
| [Graphics](#family-graphics) | 64 | Đồ họa vector sắc nét, typography, isometric/swiss grid, phẳng hiện đại nhưng có nhịp chuyển động cơ học chính xác. | `Dùng phong cách #16 (Hammered sunlight) thuộc họ Graphics: giữ camera Pull back, ánh sáng Reflected, mood Awe` |
| [Materials](#family-materials) | 60 | Đặc tả chất liệu vật lý: gốm, đồng thau, thủy tinh mờ, vải, cao su, gỗ, kim loại xước hoặc bê tông kiến trúc. | `Dùng phong cách #1 (Chased brass marquetry) thuộc họ Materials: giữ camera Pull back, ánh sáng Reflected, mood Elegant` |
| [Painting](#family-painting) | 60 | Cảm hứng hội họa màu nước, sơn dầu, mực tàu, bút vẽ thủ công với bảng màu nghệ thuật và hạt giấy/vải. | `Dùng phong cách #8 (Sunlit impasto) thuộc họ Painting: giữ camera Follow, ánh sáng Daylight, mood Playful` |
| [Nature](#family-nature) | 46 | Thiên nhiên, nước chảy, sóng biển, gió, lá rơi, khói sương và địa hình hữu cơ. | `Dùng phong cách #5 (Soot in the sun) thuộc họ Nature: giữ camera Pan, ánh sáng Sunset, mood Awe` |
| [Architecture](#family-architecture) | 42 | Không gian kiến trúc, sa bàn clay/linework, mặt đứng, lam chắn nắng, cầu thang, hình khối tối giản hoặc Art Deco. | `Dùng phong cách #20 (Gilded civic relief) thuộc họ Architecture: giữ camera Track, ánh sáng Daylight, mood Elegant` |
| [Science](#family-science) | 41 | Trực quan hóa vật lý, từ trường, quỹ đạo, sóng âm, cấu trúc phân tử, vi mô/vũ trụ. | `Dùng phong cách #25 (Solar flux filaments) thuộc họ Science: giữ camera Track, ánh sáng False colour, mood Kinetic` |
| [Sculpture](#family-sculpture) | 39 | Điêu khắc khối 3D, chạm khắc đá/gỗ/đất sét, cân bằng trọng lực và khối đặc-rỗng. | `Dùng phong cách #17 (Attic red figure) thuộc họ Sculpture: giữ camera Push in, ánh sáng Studio, mood Elegant` |
| [Print](#family-print) | 32 | Kỹ thuật in khắc gỗ, in lưới (risograph/halftone), kiến tạo bố cục tương phản mạnh kiểu Constructivism. | `Dùng phong cách #36 (Moonlit mezzotint) thuộc họ Print: giữ camera Tilt, ánh sáng Night, mood Eerie` |
| [Textile](#family-textile) | 26 | Sợi dệt, nếp gấp vải, đan lát, chuyển động mềm theo gió hoặc lực căng. | `Dùng phong cách #10 (Cable-knit relief) thuộc họ Textile: giữ camera Pull back, ánh sáng Daylight, mood Awe` |
| [Surrealism](#family-surrealism) | 24 | Siêu thực, biến hình phi trọng lực, ảo giác không gian và tỷ lệ bất ngờ. | `Dùng phong cách #14 (Flock sculpture) thuộc họ Surrealism: giữ camera Pull back, ánh sáng Daylight, mood Awe` |
| [Puppetry](#family-puppetry) | 23 | Hoạt hình đồ vật/rối (stop-motion, object animation, Bauhaus), chuyển động khớp nối rõ rệt. | `Dùng phong cách #4 (Thumbprint clay) thuộc họ Puppetry: giữ camera Locked, ánh sáng Daylight, mood Playful` |
| [Atmosphere](#family-atmosphere) | 16 | Không khí, sương mù, bụi nắng (god rays), khói nhẹ và chuyển sắc bầu trời. | `Dùng phong cách #12 (Glacial backlight) thuộc họ Atmosphere: giữ camera Fly through, ánh sáng Backlit, mood Awe` |
| [Paper](#family-paper) | 12 | Giấy cắt lớp (papercraft/origami), gấp nếp phẳng chuyển thành khối 3D dưới ánh đèn studio. | `Dùng phong cách #3 (Standing quillwork) thuộc họ Paper: giữ camera Pull back, ánh sáng Studio, mood Elegant` |

## <a id="family-optics"></a>Họ Optics (78 hiệu ứng)

> **Đặc trưng:** Ánh sáng quang học, khúc xạ, lăng kính, caustics hoặc phản chiếu chính xác vật lý. Khuyên dùng Rhai điều biến pha ánh sáng & bloom.
>
> **Prompt công thức cho họ `Optics`:** *"Hãy gọi MCP `cine3d`: `search_style_presets(family=\"Optics\", limit=5)` và gợi ý 3 lựa chọn cho cảnh `<MÔ TẢ CẢNH>`; sau đó dùng `scaffold_short_film` khởi tạo với mã đã chọn (ví dụ `#9` — `Cathedral flash glass`), tùy biến vật liệu + `motion_rhai` theo `The same pattern reads as architecture and then as a living wing.` và render thử frame kiểm tra."* 

| # | Mã | Tên phong cách | Mood | Ánh sáng | Camera | Chuyển động | Tỷ lệ | Dấu ấn thị giác (Signature) |
| ---: | --- | --- | --- | --- | --- | --- | --- | --- |
| #009 | `09a` | Cathedral flash glass | Awe | Transmitted | Follow | Flight | Room | The same pattern reads as architecture and then as a living wing. |
| #042 | `01c` | Prismatic lantern glass | Dreamlike | Emissive | Pull back | Unfold | Monumental | A travelling filament lights a cut glass bloom from below. |
| #054 | `12b` | Sequential trichrome | Tense | Overcast | Track | Impact | Landscape | Fast edges split into three colours while stationary edges stay aligned. |
| #063 | `17a` | Brilliant cut | Elegant | Studio | Pull back | Assembly | Macro | A red faceted centre settles before the surrounding diamond petals open. |
| #066 | `06d` | Occultation plate | Eerie | Backlit | Pan | Transformation | Cosmic | A segmented mirror briefly encircles the dark centre of a gravitational lens. |
| #073 | `17c` | Rain lenses | Dreamlike | Night | Change focus | Flow | Macro | Inverted architecture joins inside sliding rain before the upright building comes into focus. |
| #077 | `19c` | Haunted parquet | Eerie | Reflected | Push in | Reveal | Room | A polished floor reveals an occupant missing from the room above. |
| #079 | `20d` | Refracted breath | Playful | Underwater | Track | Flow | Intimate | A fish passes through a rising lens of air and sends a smaller one back. |
| #082 | `51a` | Raked glass apparition | Tender | Reflected | Push in | Gesture | Room | The stage remains visible through a dancing body whose hem rests on a far smaller pair of hands. |
| #084 | `96a` | Knife-edge schlieren | Playful | Transmitted | Follow | Impact | Intimate | An invisible puff draws its own bright and dark edges as it crosses a luminous plate. |
| #086 | `81a` | Snell’s window | Awe | Underwater | Locked | Impact | Intimate | A circle of open sky breaks into mirror fragments as a nose crosses the waterline. |
| #090 | `36b` | Porcelain lithophane grotto | Tender | Transmitted | Push in | Reveal | Monumental | A warm portrait appears inside an unbroken wall as light takes shorter paths through the ceramic. |
| #091 | `96b` | Light in flight | Dreamlike | Emissive | Track | Reveal | Room | A bright point races down a folded light path and peels the dark from a curved subject in luminous slivers. |
| #093 | `81b` | Inferior mirage | Kinetic | Daylight | Track | Pursuit | Landscape | A second gallop hangs upside down under the first until a low ridge cuts through the image. |
| #094 | `111b` | Load-bearing sunbeams | Kinetic | Backlit | Follow | Impact | Room | A beam hardens into a tread just before contact, then its illuminated ribs flex under the landing. |
| #098 | `96c` | Ripple caustics | Playful | Transmitted | Push in | Impact | Intimate | Concentrated light traces crossing wave fronts as they meet again at the opposite focus of a pool. |
| #099 | `66c` | Cylindrical mirror caricature | Mischievous | Reflected | Push in | Reveal | Intimate | A seemingly careless splash of lipstick on a flat tray draws a precise kiss on a silver cylinder. |
| #100 | `81c` | Diving bell silver | Tender | Underwater | Follow | Release | Macro | A mirrored coat separates from the animal and keeps its shine as it inflates the roof. |
| #104 | `36d` | Flameworked glass calligraphy | Elegant | Transmitted | Track | Impact | Room | Each bent glass sliver writes a different quivering line on the wall. |
| #107 | `81d` | Cathedral surf | Awe | Transmitted | Fly through | Impact | Landscape | A headland reappears in folds of luminous water as the falling crest closes around the lens. |
| #110 | `52a` | Flash wall acrobatics | Playful | Emissive | Track | Balance | Room | A bright wall holds the silhouette of a pose long after the performers have separated. |
| #166 | `54a` | Corner shop hemisphere | Playful | Reflected | Push in | Balance | Room | A whole shop bends into one oval so a gesture at the far edge can save the day. |
| #168 | `99a` | Frustrated reflection | Tense | Transmitted | Push in | Release | Macro | A fan of brilliant ribs goes dark one contact at a time, leaving the lifted pads fully visible. |
| #171 | `114a` | Needle-eye landscapes | Dreamlike | Daylight | Push in | Reveal | Landscape | The eye of a rising needle opens into a shop where the shoreline fits between two hands. |
| #173 | `54b` | Barbershop silver | Eerie | Reflected | Push in | Reveal | Intimate | A warm face seen through missing silver and a cold face in the reflection appear to look straight at one another. |
| #180 | `54c` | Bass bell street | Kinetic | Reflected | Pull back | Reveal | Street | A drummer marches down one unbroken strip of brass before stepping into view beside the horn. |
| #185 | `114c` | Weather through a pocket | Playful | Overcast | Push in | Flow | Intimate | A storm shrinks to the width of a stitch and swells back out above a windmill inside the coat. |
| #208 | `55c` | Torch calligraphy | Awe | Emissive | Push in | Gesture | Monumental | Each glowing tube writes a broad orange stroke whose fine parallel lines follow the angling wrist. |
| #253 | `72a` | Zebra reflection studio | Kinetic | Reflected | Track | Unfold | Street | The car moves through a fixed ladder of light. White bands travel over the bodywork until the air brake lifts a whole rung away. |
| #254 | `87a` | A lake on one eyelid | Tense | Reflected | Push in | Reveal | Macro | The trees remain outside the eye while a milky membrane overtakes the pupil from within. |
| #255 | `117a` | Box-shaped pressure waves | Kinetic | Daylight | Track | Impact | Street | A tunnel of warped sunlight sends the canopies flying one bay at a time. |
| #267 | `72c` | Streamlining by light pipe | Kinetic | Emissive | Follow | Unfold | Street | A luminous contour follows the moving suspension and breaks into two broad hooks as the machine rights itself. |
| #271 ★ | `57d` | Tilt-shift miniatures | Playful | Daylight | Follow | Pursuit | Street | Focus runs through the tyres and fruit while the awnings ahead and behind turn to soft candy stripes. |
| #280 | `103a` | Zebra deflectometry | Kinetic | Reflected | Track | Release | Intimate | Stationary inspection stripes buckle in the reflection as the metal springs through its original shape and straightens. |
| #287 | `103b` | Air-gap interference | Elegant | Reflected | Tilt | Transformation | Macro | The slightest shift between two clear surfaces pulls a sequence of spectral rings out of round. |
| #288 | `73b` | Vacuum fluorescent dashboard | Tense | Emissive | Pull back | Flow | Macro | Fixed segments glow in sequence under a moving reflection while the paper outside catches the last gust. |
| #299 ★ | `58d` | Split-level underwater photography | Playful | Underwater | Locked | Reveal | Intimate | A moving waterline reveals two sizes of the same face, with the dry eye briefly smaller than its submerged twin. |
| #302 | `73d` | Edge-lit acrylic annunciators | Elegant | Emissive | Pull back | Reveal | Room | A different edge catches amber on every floor and the selected stroke cuts through a forest of cold reflections. |
| #303 | `88d` | The icicle beneath the ice | Eerie | Underwater | Tilt | Growth | Intimate | The pale lip stays bright while the seafloor shows through an almost transparent shaft. |
| #308 | `104a` | Projection workshop | Playful | Studio | Orbit | Turn | Intimate | Two hard coloured shadows trade places as the same solid turns between a pair of perpendicular screens. |
| #310 | `89a` | Liquid armour on sea kale | Playful | Transmitted | Follow | Impact | Macro | A silver edge sweeps the leaf and returns to the air as a belt of gold. |
| #311 | `119a` | Hinged water mirrors | Mischievous | Sunset | Pull back | Balance | Landscape | The reflected horns push against the water and one edge of the pool lifts like a lid. |
| #317 | `89b` | A web made of suns | Dreamlike | Backlit | Push in | Release | Macro | A single moving fan of golden reflections picks out the tension in nearly invisible silk. |
| #318 | `119b` | Dissenting convex mirrors | Mischievous | Studio | Track | Release | Room | Three polished cylinders contain three increasingly disobedient versions of the same porter. |
| #330 | `74d` | Waterline fragrance | Elegant | Transmitted | Track | Impact | Intimate | A straight boundary cuts the seal in two and the same optics scatter its colour through the rising wave. |
| #345 | `90b` | A cave hung with fishing lines | Dreamlike | Emissive | Pull back | Collision | Intimate | Each bead carries a diminishing copy of the light hanging above its strand. |
| #352 | `90c` | Wing leather at dawn | Tender | Transmitted | Pull back | Unfold | Intimate | Warm light passes through stretched skin but the stacked folds cast wine-red bands on one another. |
| #366 | `91a` | A thousand little eclipses | Awe | Daylight | Track | Reveal | Intimate | One eclipse becomes hundreds of small suns, wider on the path than on the animal. |
| #371 | `106b` | String envelopes | Elegant | Emissive | Orbit | Release | Intimate | A bright hairline widens into a translucent spindle whose brightest edges mark the turning points. |
| #376 | `61c` | Runway shimmer | Mischievous | Sunset | Track | Transformation | Street | The wheels split into boiling strips under a driver whose cap remains sharp above the hot air. |
| #380 | `91c` | The green well | Quiet | Transmitted | Push in | Release | Intimate | Patches of colour deepen and change hue where the sun sees more than one translucent layer. |
| #381 | `121c` | Negative tailoring | Mischievous | Transmitted | Orbit | Transformation | Intimate | A moving pocket of air has the cut of a dinner jacket, right down to its lapels. |
| #409 | `122c` | Recursive floodwater | Playful | Underwater | Overhead | Impact | Street | Each splash clears to show the same boot striking the next square through a sheet of moving water. |
| #414 | `77d` | Flush black glass | Elegant | Reflected | Pull back | Reveal | Intimate | A bright seam opens in a black mirror and the vertical fins grow in two directions at once. |
| #418 ★ | `63a` | Camera obscura | Playful | Transmitted | Pan | Reveal | Intimate | An upside-down world folds over the features of a second scene and vanishes in direct sun. |
| #427 | `108b` | Dark-field suspension | Awe | Transmitted | Push in | Assembly | Microscopic | Transparent edges kindle against black as the moving liquid tips each facet towards an annular condenser. |
| #429 | `93b` | Running on holes | Kinetic | Underwater | Track | Impact | Intimate | A glossy air pocket makes the invisible support under each stride visible. |
| #441 | `108d` | Stacked focal relief | Elegant | Reflected | Change focus | Reveal | Microscopic | The sharp region climbs through turning gears until both sides of a tiny break can be inspected and joined. |
| #446 | `64a` | Laminated impact | Tense | Reflected | Change focus | Impact | Intimate | The impact splits a face into dozens of reflected angles while one clear island keeps an eye in focus. |
| #447 | `49a` | Parabolic mirror cabinet | Mischievous | Reflected | Pull back | Reveal | Intimate | A solid-looking miniature at the opening disappears as soon as the upper mirror tilts, leaving its moving source underneath. |
| #450 | `94a` | A lake keeps the stars | Awe | Night | Locked | Impact | Landscape | A long shutter turns a steady sky into arcs and a disturbed reflection into short rungs. |
| #457 | `94b` | Eyes along the flood line | Eerie | Night | Track | Reveal | Landscape | A small change in gaze switches on a pair of amber returns deep inside a cool blue scene. |
| #468 | `49d` | Hinged looking-glass chorus | Playful | Reflected | Push in | Release | Room | A whole chorus keeps step with a single pair of wooden shoes as two mirrors close. |
| #469 | `109d` | Soap-film saddle | Elegant | Reflected | Orbit | Rupture | Macro | A rainbow catches in a shrinking waist and flies apart into two rippling mirrors. |
| #474 ★ | `65a` | Wet-plate collodion portraiture | Tender | Transmitted | Push in | Reveal | Intimate | An oblique edge turns a luminous negative into a silver positive while a moving sitter keeps two profiles. |
| #476 | `110a` | Structured-light repair | Eerie | Emissive | Orbit | Transformation | Intimate | The same bright band takes a jagged path over a crushed cheek and a long smooth curve over the restored smile. |
| #484 | `80b` | Peeling blacklight tape | Elegant | Emissive | Follow | Pursuit | Room | A painted line looks flat until it lifts and twists, catching invisible pools of ultraviolet light. |
| #486 | `125b` | Invisible rain shelter | Tender | Night | Tilt | Reveal | Street | A patch of dry cobbles travels between five waterfalls until a rising camera reveals the fingers they spill from. |
| #488 ★ | `65c` | Swing-lens panoramic photography | Mischievous | Daylight | Pan | Reveal | Room | A curved group photograph opens to reveal the same cook holding the same copper pot at both ends. |
| #500 | `125d` | Electrical contact drawing | Playful | Emissive | Push in | Flight | Room | A fork of light catches on wet whiskers and draws a smiling swimmer out of the dark. |
| #505 | `127a` | Reflections in a train window | Quiet | Reflected | Track | Reveal | Room | A lamp stays in the glass as a whole valley rushes through it. The passing tunnel wall makes a dim travelling companion visible. |
| #524 | `131d` | Hand-bent neon script | Elegant | Emissive | Track | Reveal | Room | A fine hot core sits inside a coloured glass rim. Cool reflections travel across the unlit lengths before the gas catches, then the same stroke appears in the glazed wall and polished counter. |
| #538 | `135b` | Frosted glass interface | Playful | Transmitted | Locked | Reveal | Macro | A clear lens travelling across a frosted pill brings each choice into focus. The lens casts a short shadow and the outer glass carries a longer one. |
| #551 | `138c` | Early ray-traced CGI | Playful | Reflected | Orbit | Collision | Room | Polished primitives mirror a bright square lamp and a tiled floor. The glass turns the same grid upside down against a strip of blue sky. |
| #585 | `147a` | Petzval portrait | Tender | Backlit | Track | Turn | Intimate | The eyes stay sharp in a small central field. Round highlights just behind the head stretch into tangential crescents near the corners, making still trees seem to swirl. |
| #586 | `147b` | Bright-field glass photography | Elegant | Transmitted | Push in | Balance | Intimate | A luminous diffuser fills the centre of a clear vessel while two black flags draw out its contour. The thick foot contains an inverted copy of the studio. |
| #604 | `151d` | Lenticular 3D print | Playful | Reflected | Locked | Reveal | Intimate | Fine vertical lenses run across the face of a rigid card. The border turns as a single object while near and far details slide in opposite directions inside it. |
| #605 | `152a` | Glossy eco-futurism | Dreamlike | Daylight | Track | Growth | Landscape | A clear glossy sphere magnifies an immaculate piece of nature. Lime foliage, cyan water and rounded white technology share the same bright sky and curved reflections. |

## <a id="family-cinematography"></a>Họ Cinematography (67 hiệu ứng)

> **Đặc trưng:** Ngôn ngữ điện ảnh cổ điển, góc máy điện ảnh, mặt đường ướt/đêm/ngược sáng, chiều sâu trường ảnh và độ phơi sáng Night Shift.
>
> **Prompt công thức cho họ `Cinematography`:** *"Hãy gọi MCP `cine3d`: `search_style_presets(family=\"Cinematography\", limit=5)` và gợi ý 3 lựa chọn cho cảnh `<MÔ TẢ CẢNH>`; sau đó dùng `scaffold_short_film` khởi tạo với mã đã chọn (ví dụ `#11` — `Slipstream basalt`), tùy biến vật liệu + `motion_rhai` theo `Ribbed orange cloth stays sharp while the canyon streaks past.` và render thử frame kiểm tra."* 

| # | Mã | Tên phong cách | Mood | Ánh sáng | Camera | Chuyển động | Tỷ lệ | Dấu ấn thị giác (Signature) |
| ---: | --- | --- | --- | --- | --- | --- | --- | --- |
| #011 | `11a` | Slipstream basalt | Tense | Backlit | Follow | Flight | Landscape | Ribbed orange cloth stays sharp while the canyon streaks past. |
| #021 | `15b` | Solarised silver | Mischievous | Reflected | Pull back | Pursuit | Street | Reversed highlights draw a silver edge around a deadpan overtake. |
| #034 | `07c` | Salt mirror | Kinetic | Sunset | Track | Release | Landscape | A mirror surface doubles the abrupt expansion of a drag chute. |
| #072 | `19b` | Floodlit high speed | Tense | Night | Follow | Impact | Intimate | A wet net brings a long shot right up against the lens. |
| #080 | `19d` | Amber stunt print | Kinetic | Sunset | Pan | Impact | Street | A sharp checker stripe cuts through warm dust and tumbling foreground fruit. |
| #089 | `51b` | Foreground precipice | Playful | Sunset | Track | Reveal | Street | Two precarious rooftops come apart sideways into a street model and a pair of modest stunt platforms. |
| #096 | `51c` | Burning back projection | Mischievous | Backlit | Locked | Rupture | Intimate | A travelling street sticks, blisters and floods the painted bonnet with light while the driver carries on. |
| #119 | `97b` | Chronophotographic ranks | Kinetic | Sunset | Track | Flight | Street | Sunlit casts hold each stride at its original spot, opening a clear stretch of air for the jumper. |
| #122 ★ | `112b` | Mixed frame rate action | Kinetic | Daylight | Follow | Pursuit | Street | Held shoulders break against smooth running gear until both bodies spring into full motion at the tightest clearance. |
| #194 | `55a` | Slit finish | Tense | Daylight | Follow | Pursuit | Street | The runners enter a horizontal record of time, which stretches the planted feet and separates a hand from a winning torso. |
| #201 | `55b` | Ring flash rodeo | Playful | Night | Follow | Flight | Room | A curved chain of brim silhouettes makes the spin visible along the throw. |
| #215 | `55d` | Whip blades | Kinetic | Daylight | Follow | Gesture | Room | A single pass of the shutter records two reversals in one rigid length of steel. |
| #250 ★ | `57a` | Film noir | Tense | Chiaroscuro | Push in | Pursuit | Intimate | Bars of white rake the stairs and the lovers disappear from the beam a moment before a uniform passes. |
| #257 ★ | `57b` | Golden Age Hollywood musical | Playful | Studio | Pull back | Unfold | Room | A soloist starts a wave of opening books and a crane turns the chorus into two scrolls of ivory. |
| #264 ★ | `57c` | Three-strip Technicolor | Mischievous | Studio | Track | Reveal | Room | A yellow uniform stays still against moving fields of blue while a new primary colour bursts out from inside the cloth. |
| #278 ★ | `58a` | Chiaroscuro cinematography | Tender | Chiaroscuro | Orbit | Gesture | Intimate | The nose splits a bright mask from a dark cheek while a fingertip casts the first sign of its arrival. |
| #285 ★ | `58b` | Hyperreal macro photography | Quiet | Studio | Track | Release | Macro | A single contact reveals the scale of the materials when the wire springs away and skin remembers the pressure. |
| #290 | `118b` | Local slow motion | Kinetic | Sunset | Follow | Pursuit | Street | A short airborne gesture stays alive while another body completes a much longer journey beneath it. |
| #292 ★ | `58c` | Climbing photography | Tense | Daylight | Handheld | Balance | Landscape | The taped fingertips nearly touch the lens while the other end of the rope dwindles to a speck. |
| #334 ★ | `60a` | Hand-tinted silent comedy | Mischievous | Studio | Locked | Reveal | Room | Every inverted face sings from the same silver print while red lips and green cuffs stray a fraction beyond their outlines. |
| #338 | `90a` | Light through a molehill | Playful | Backlit | Push in | Reveal | Intimate | The widening exit lights the room before the digger arrives. |
| #341 ★ | `60b` | Neon cyberpunk | Tense | Night | Track | Reveal | Room | Alternating pink and cyan reflections fracture across swinging vinyl before the light tightens to a line across one eye. |
| #348 ★ | `60c` | Panning sports photography | Kinetic | Daylight | Pan | Pursuit | Street | The eye holds still as the fence sweeps past the muzzle and the track blurs beneath the feet. |
| #355 ★ | `60d` | Split-diopter suspense | Tense | Chiaroscuro | Locked | Reveal | Room | The distant ruby and a huge, damp ear both resolve as the passing uniform slips between two different degrees of blur. |
| #359 | `90d` | The spiral room | Mischievous | Reflected | Locked | Reveal | Macro | Peach light carries around the shell’s ridges while a narrow window onto the reef starts to roll. |
| #385 | `106d` | Stroboscopic whirl | Kinetic | Daylight | Orbit | Turn | Room | A gauge needle climbs as crisp stripes appear to turn slowly on a shaft that bows through resonance. |
| #425 ★ | `63b` | 1980s music video | Kinetic | Studio | Track | Impact | Room | Three complementary shadows echo every punch and merge into one black profile as the lights close in. |
| #432 ★ | `63c` | Natural-light social documentary | Tender | Reflected | Handheld | Gesture | Intimate | A smile starts before the washing hides it. The operator sidesteps and catches the laugh off-centre in reflected pool light. |
| #439 ★ | `63d` | German Expressionist cinema | Eerie | Night | Track | Reveal | Street | A black silhouette breaks into impossible limbs across a forest of leaning doors. |
| #481 ★ | `65b` | Analogue video art | Mischievous | Emissive | Track | Gesture | Room | A white glove keeps moving deeper into a spiral of blue-green television glass. |
| #482 ★ | `50b` | Feature CGI with squash and stretch | Kinetic | Daylight | Follow | Impact | Room | The cook stretches into the reach and broadens under the landing as a second squeeze travels up the stack. |
| #495 ★ | `65d` | Photo booth portraiture | Playful | Studio | Pull back | Gesture | Intimate | Four square portraits catch the same velvet folds behind two laughing faces, one face and finally no faces at all. |
| #501 | `126a` | Expressive feature animation | Tender | Daylight | Push in | Gesture | Intimate | The first smile stays in the lips. The second lifts both cheeks into the lower lids, carrying a pair of bright window reflections with it. |
| #503 | `126c` | Wet streets at night | Dreamlike | Night | Locked | Turn | Street | A headlamp pulls a broken column of gold through long streaks of red and turquoise on rain-blackened asphalt. |
| #504 | `126d` | High-key black-and-white photography | Elegant | Overcast | Follow | Flight | Intimate | White feathers open against pale water and white sky. A black bill and two fine dark legs hold the silhouette together. |
| #506 | `127b` | White seamless packshot | Elegant | Studio | Orbit | Gesture | Intimate | Broad reflections break into fine scallops over white glaze while soft shadows pin the feet to an almost white floor. |
| #507 | `127c` | Black-on-black rim lighting | Elegant | Studio | Orbit | Unfold | Intimate | A thin cool reflection sweeps over piano black shells. A softer broken edge picks out the padded leather against the same black field. |
| #508 | `127d` | Tone-on-tone studio colour | Playful | Studio | Push in | Balance | Room | The bird, pool and backdrop share one pink scale. The sharp cast shadow crosses a curved rim while the softer reflection breaks into rings. |
| #531 | `133c` | Romantic fairy-tale CGI | Tender | Emissive | Push in | Gesture | Intimate | Carry the glow from a tiny visitor across satin, skin and the eyes. Let a long turn through the wrist and neck end in a delicate contact, then hold for the expression. |
| #547 | `137c` | Anthropomorphic feature comedy | Playful | Studio | Pull back | Gesture | Intimate | A formal coat stays almost perfectly still as two unruly ears launch and catch the hat. |
| #549 | `138a` | Mechanical pantomime | Tender | Daylight | Push in | Gesture | Street | A rigid machine notices something by lifting its working end. The elbow leans in and the last small swing at the hook reveals how carefully it has stopped. |
| #555 | `139c` | Circuit board macro | Elegant | Studio | Track | Flow | Macro | A narrow plane of focus travels over green solder mask. Reflections slip around tiny bent pins while plated holes, component markings and gold bond wires give the board its scale. |
| #566 | `142b` | Low-pressure sodium night | Quiet | Night | Track | Reveal | Street | A narrow amber spectrum collapses every surface to one hue. A passing beam brings the paint colours back one strip at a time. |
| #567 | `142c` | Epic moonlit silhouette | Awe | Backlit | Push in | Reveal | Monumental | A single dark contour turns against a vast pale disc. Tiny windows and a startled flock put a familiar scale beneath the silhouette. |
| #568 | `142d` | Single practical lighting | Tender | Chiaroscuro | Push in | Rupture | Intimate | A visible source motivates each shadow, reflection and change of exposure. The face comes to life when it turns into the light. |
| #569 | `143a` | Searchlight in sea fog | Tense | Night | Track | Reveal | Landscape | A moving cone of light reveals airborne moisture. A wing interrupts the beam and casts one shadow through both fog and canvas. |
| #570 | `143b` | Long-lens aerial perspective | Quiet | Backlit | Pan | Flight | Landscape | A long lens brings far-apart subjects into the same patch of sky. Contrast falls away with distance until a succession of ridges dissolves into the light. |
| #571 | `143c` | Pushed black-and-white 35 mm | Kinetic | Chiaroscuro | Handheld | Impact | Intimate | A hard lamp picks out a bead of water or a chrome edge against a deep, grainy black. The mid-tones climb steeply into those silver highlights. |
| #572 | `143d` | Reflected infrared photography | Dreamlike | Daylight | Track | Turn | Landscape | Sunlit leaves and reed blades glow almost white against a black sky. Dark fabric and bark retain their texture, even when they share the same sunlight. |
| #573 | `144a` | Tungsten-balanced colour negative | Tender | Night | Push in | Reveal | Street | Street light goes deep blue around an amber shop interior. Bulbs keep hot white centres with a thin copper fringe, while the bread holds its crust colour. |
| #574 | `144b` | Bleach bypass print | Kinetic | Overcast | Track | Release | Intimate | Hard black recesses, glancing silver edges and a residue of oxide red. The moving surface reveals a little more colour whenever it leaves the reflection. |
| #575 | `144c` | Super 8 daylight reversal | Playful | Daylight | Handheld | Impact | Landscape | Dense red and yellow vinyl against a turquoise sea, with pearly whites that run quickly into the shoulder. The small gate wanders slightly as the operator follows the bounce. |
| #581 | `146a` | Rotating polariser | Quiet | Reflected | Track | Reveal | Intimate | The lens turns through a half circle. A reflected canopy thins to a veil and builds back up while a lily on the surface keeps its full colour. |
| #582 | `146b` | Anamorphic focus pull | Dreamlike | Night | Change focus | Reveal | Intimate | A short slide and a single change of focus trade a ring of upright ovals for the spokes and cabins of a ride. One hard lamp leaves a fine horizontal blue streak. |
| #583 | `146c` | Vertigo dolly zoom | Awe | Backlit | Pull back | Reveal | Cosmic | A figure holds the same size while the foreground folds inward and a far object grows until it fills the sky. |
| #584 | `146d` | Rear-curtain flash | Kinetic | Studio | Track | Turn | Intimate | Two glowing wheels draw amber trails through blue shadow. At the leading edge a white flash picks out the eyelets and crossed laces. |
| #588 | `147d` | Hard sunlight still life | Playful | Daylight | Orbit | Reveal | Intimate | A low, hard key projects a second silhouette onto a field of yellow. The transparent lenses colour the light inside the sharp shadow of the frame. |
| #589 | `148a` | Dappled daylight | Quiet | Daylight | Locked | Flow | Intimate | A pattern of leaves bends over a rounded jug, opens into a pool of light and softens on the plaster behind it. One stem moves with the same breeze. |
| #590 | `148b` | Split lighting with colour gels | Elegant | Studio | Orbit | Reveal | Macro | Two opposing strips of coloured light divide a neutral sculpture into warm and cool faces. The ridges break up the boundary and the glossy centre shows both sources. |
| #611 | `153c` | Automotive strip lighting | Elegant | Studio | Orbit | Reveal | Room | Moving strips of white light trace the curves of a stationary car. Long unbroken reflections describe the bonnet and doors before the camera reaches a low side view. |
| #612 | `153d` | Tilt-shift time-lapse photography | Playful | Daylight | Track | Pursuit | Street | A high oblique view and a sharply tilted plane of focus turn a whole waterfront into a working model. The traffic sorts itself into bands of different speeds. |
| #613 | `154a` | Luxury watch photography | Elegant | Studio | Orbit | Turn | Macro | A narrow rake of light picks out minute repeated cuts in an enamel-blue surface. A second, cleaner reflection runs along the rounded precious metal edge. |
| #614 | `154b` | Backlit beverage photography | Elegant | Backlit | Push in | Flow | Macro | The brightest light comes through the drink, revealing its colour and clarity. A cold rim of light separates the outside beads from the rising bubbles. |
| #615 | `154c` | Aerial wildlife tracking | Awe | Daylight | Follow | Flight | Landscape | A wide lens flies beside the animal and slips behind it as a gorge opens below. Nearby treetops rush past while distant ridges shift slowly through haze. |
| #618 | `155b` | Levitating food photography | Playful | Studio | Orbit | Assembly | Intimate | A full sandwich hangs in the air in six distinct bands. The space between them closes from the bottom up. |
| #621 | `156a` | Editorial double exposure | Dreamlike | Backlit | Track | Flight | Landscape | A landscape keeps its own horizon inside a walking animal. Echo the curve of its back with the ridges and let one element of the second exposure cross the outline. |
| #622 | `156b` | Product colourway lineup | Elegant | Studio | Pull back | Reveal | Room | One product gives way to a shallow fan of identical forms in three finishes. Dark fittings, the width of the reflections and a common contact shadow tie them together. |

## <a id="family-graphics"></a>Họ Graphics (64 hiệu ứng)

> **Đặc trưng:** Đồ họa vector sắc nét, typography, isometric/swiss grid, phẳng hiện đại nhưng có nhịp chuyển động cơ học chính xác.
>
> **Prompt công thức cho họ `Graphics`:** *"Hãy gọi MCP `cine3d`: `search_style_presets(family=\"Graphics\", limit=5)` và gợi ý 3 lựa chọn cho cảnh `<MÔ TẢ CẢNH>`; sau đó dùng `scaffold_short_film` khởi tạo với mã đã chọn (ví dụ `#16` — `Hammered sunlight`), tùy biến vật liệu + `motion_rhai` theo `Over a thousand raised metal discs resolve into a single sunburst.` và render thử frame kiểm tra."* 

| # | Mã | Tên phong cách | Mood | Ánh sáng | Camera | Chuyển động | Tỷ lệ | Dấu ấn thị giác (Signature) |
| ---: | --- | --- | --- | --- | --- | --- | --- | --- |
| #016 | `16a` | Hammered sunlight | Awe | Reflected | Pull back | Assembly | Monumental | Over a thousand raised metal discs resolve into a single sunburst. |
| #033 | `15c` | Echo contours | Tender | Emissive | Orbit | Gesture | Intimate | A pulse disturbs the contour spacing of two figures and leaves a coloured trace. |
| #071 | `14d` | Phosphor contouring | Kinetic | Emissive | Track | Flight | Landscape | Horizontal luminous sections describe a gallop through moving bands of light. |
| #085 | `66a` | Anamorphic freight graphics | Playful | Daylight | Overhead | Assembly | Street | A camera rising over ribbed roofs makes fragments of road paint snap together as a single traffic sign. |
| #088 | `21b` | Ballpoint tangles | Playful | Studio | Push in | Release | Intimate | Blue scribbles swell with a breath, casting their own dense shadows where the coils crowd together. |
| #092 | `66b` | Sunshade pictograms | Mischievous | Daylight | Overhead | Impact | Monumental | A black shadow squints on the rippled pool surface while the swimming lanes and diving board hold still. |
| #095 | `21c` | White correction pen | Mischievous | Chiaroscuro | Fly through | Reveal | Room | Interrupted white ridges tunnel into deep black until an upside-down face resolves between them. |
| #102 | `21d` | Continuous vermilion contour | Kinetic | Daylight | Follow | Flight | Street | A single line travels round the joints and tightens to hairline pressure as it changes direction. |
| #106 | `66d` | Couture in negative space | Elegant | Chiaroscuro | Push in | Reveal | Room | Two faces cut the waist and flare of an empty gown as a line of crimson light picks out its seams. |
| #134 ★ | `67d` | Swiss International Typographic Style | Elegant | Daylight | Pull back | Reveal | Monumental | The train emerges through a counter and finishes a red rule in an asymmetric grid of black figures. |
| #136 ★ | `112d` | Cel shading | Kinetic | Chiaroscuro | Pull back | Collision | Room | Moving window light cuts the rigid visor into three tones while a white glint travels along the wrist guard. |
| #162 | `68d` | Confectionery in register | Playful | Studio | Pull back | Release | Intimate | A printed diagonal and eight sticks of candy share a pattern until gravity sorts the paper from the sugar. |
| #197 | `70a` | Variable width race numerals | Kinetic | Studio | Follow | Transformation | Intimate | A racing numeral takes the rider’s effort into its strokes, swelling and pitching forward with every twist. |
| #203 | `100b` | Travel-time terrain | Tense | Night | Follow | Transformation | Street | A closed crossing raises the far district on copper folds and a shorter route lowers it again. |
| #211 | `70c` | Fluted slab serifs | Playful | Overcast | Overhead | Flow | Street | The walls of a waterslide draw a lowercase g, with its ear catching rain and its foot curling into a jump. |
| #218 | `70d` | Monoline punctuation rigging | Playful | Sunset | Pull back | Reveal | Monumental | A constant steel section traces the curve of the question mark and a real load supplies its dot. |
| #224 | `101a` | Following cutaway | Playful | Studio | Track | Release | Intimate | A striped cut edge follows the obstruction through every rib of a moving machine. |
| #231 | `101b` | Exploded axial drawing | Kinetic | Studio | Push in | Assembly | Intimate | Components separate like a parts catalogue while the enlarged cam pair continues turning under load. |
| #234 ★ | `116b` | Voxel art animation | Playful | Daylight | Follow | Flight | Street | Road, tyre, pigeon and chimney share the same square measure, even as separate parts rotate. |
| #239 ★ | `71c` | Psychedelic poster | Kinetic | Studio | Fly through | Transformation | Room | A rolling breath turns the brasswork into swollen orange lettering. Every purple gap becomes a second contour. |
| #260 | `72b` | Split chevron camouflage | Mischievous | Daylight | Track | Reveal | Street | An orange chevron disguises two vans as one wide truck. Only the right van keeps the point when they part. |
| #281 | `73a` | Magnetic flip signs | Mischievous | Daylight | Push in | Impact | Street | A misplaced direction survives the first clattering wave and disappears only when the frame shakes. |
| #372 | `76b` | Racquet string graphics | Kinetic | Studio | Orbit | Collision | Intimate | A hot pink target caves in one string at a time and snaps back into rings. |
| #386 | `76d` | Banded pole graphics | Tense | Sunset | Follow | Release | Street | Black and yellow rings sweep from a deep bow into a straight line as the vaulter turns upside down. |
| #399 | `107b` | Braided sorting machine | Mischievous | Studio | Follow | Flow | Room | A flow diagram becomes a working interchange where a burst of parcels physically widens its route. |
| #428 | `78b` | Radial breakfast layout | Playful | Studio | Overhead | Balance | Room | At table height, the repeated shapes hide a circle. As the camera settles directly above them, one moving piece slips into its only gap. |
| #456 ★ | `79b` | Pop Art | Mischievous | Studio | Track | Flight | Room | The same fish repeats in four colours until a silver one leaps free of the pattern. |
| #463 ★ | `79c` | Op Art | Kinetic | Studio | Track | Release | Room | The foam actually squeezes while the rigid striped wall only appears to swell. |
| #509 | `128a` | Two-tone graphic silhouettes | Kinetic | Backlit | Track | Gesture | Street | A single diagonal reverses the rider, the three rotating spokes and the road. Slim gaps keep the closest limbs legible where one solid crosses another. |
| #510 | `128b` | Digital rain | Awe | Emissive | Follow | Flow | Monumental | White-green heads race down columns of dimmer type. A turning body briefly carries the same alphabet on its skin. |
| #517 | `130a` | Sachplakat object poster | Playful | Studio | Push in | Release | Macro | One oversized product and one short word share a bare field of colour. A single cast shadow makes the object stand clear of the ink. |
| #521 | `131a` | Variable-width kinetic typography | Kinetic | Studio | Orbit | Unfold | Intimate | A heavy sans headline changes proportion from one end to the other. Three thin bands run around the dark edges and show the depth of the bend. |
| #522 | `131b` | Didone fashion masthead | Elegant | Studio | Push in | Release | Intimate | Vertical stress, very thin unbracketed serifs and upright black stems set the rhythm. One continuous red fold passes through a counter and across the baseline. |
| #523 | `131c` | Y2K liquid chrome lettering | Playful | Reflected | Orbit | Release | Macro | Round italic strokes carry a dark horizon between broad white softboxes. Pink and blue kicks bend back through the joins as the letters turn. |
| #525 | `132a` | Hidden-line instruction drawing | Elegant | Studio | Pull back | Unfold | Intimate | A heavy ink contour encloses white parts. Finer strokes stop at the first solid surface and a single spot red picks out the moving linkage. |
| #529 | `133a` | Kinetic action anime | Kinetic | Sunset | Follow | Flight | Street | Compress the body hard before takeoff, hold the airborne silhouette and spend the fastest drawings on one luminous sweep. Hair and silk describe the movement a beat later. |
| #530 | `133b` | Retro mecha anime | Awe | Daylight | Pull back | Unfold | Monumental | Break a bold three-colour silhouette into mitred armour, black intake fields and tight chrome highlights. Interrupt a steady camera retreat with short hydraulic movements and a final bank. |
| #533 | `134a` | Colour ASCII art | Playful | Emissive | Locked | Turn | Intimate | Lines of amber type follow the curvature of a face. Dense capitals catch the light, punctuation holds the half tones and two emerald eyes break the colour rule. |
| #534 | `134b` | One-bit ordered dithering | Mischievous | Night | Locked | Gesture | Landscape | Every dot is ivory or midnight. An eight by eight threshold screen turns the rotating shaft of light into a procession of increasingly dense chequers. |
| #535 | `134c` | Isometric pixel art | Playful | Daylight | Locked | Release | Street | Two pixels across for every one down. Three-tone ramps and an ink-dark contour separate the working parts of a little cutaway world. |
| #536 | `134d` | Hidden-line wireframe | Elegant | Emissive | Orbit | Flow | Intimate | Luminous mint meridians describe solid volumes against a near-black field. A second mesh in amber runs out of the spout and rises inside the cup. |
| #537 | `135a` | Soft 3D app icon | Playful | Studio | Locked | Release | Macro | A pictogram in soft satin relief performs a small trick on its own tile. One bright badge carries the whole change of state. |
| #539 | `135c` | Mesh gradient abstraction | Elegant | Studio | Locked | Flow | Intimate | One broad surface carries several merging pools of colour. A travelling twist brings the far side forward without a cut or a colour seam. |
| #540 | `135d` | Responsive modular layout | Playful | Studio | Locked | Transformation | Intimate | Rounded compartments trade space across fixed gutters. Each miniature responds to its new proportions by revealing more scenery, changing arrangement or redrawing its route. |
| #552 | `138d` | Synthwave | Kinetic | Sunset | Follow | Flight | Landscape | A giant striped sun holds the horizon as violet triangles stream past, their colours flashing on the bevels of a low wedge. |
| #553 | `139a` | Digital glitch | Mischievous | Daylight | Track | Rupture | Room | Horizontal jumps in position and time break up a single moving object. Red and cyan edges leak into short runs of missing data as its parts slide apart. |
| #556 | `139d` | Knolling | Playful | Studio | Overhead | Assembly | Intimate | Loose tools square up in groups. Three graphite points, a notebook edge and the ends of the handles all come close to one line. |
| #558 | `140b` | Split-screen match cut | Mischievous | Studio | Locked | Impact | Intimate | Three sets share the same horizon. A single yellow ball crosses both joins and changes its meaning when it lands. |
| #560 | `140d` | Sports broadcast opener | Kinetic | Studio | Orbit | Reveal | Room | An orbiting camera catches two arcs travelling at different speeds around a single sporting emblem. The open blades close into a crest as the orbit settles. |
| #563 | `141c` | Force-directed network | Kinetic | Studio | Orbit | Rupture | Intimate | Two airy clusters on ivory move under the pull of their links. The bridge recoils when it breaks and the arriving pulse changes a whole community from grey to orange. |
| #564 | `141d` | Global flow map | Awe | Emissive | Orbit | Flow | Cosmic | Amber traffic rides raised great-circle arcs over a cool dotted globe. The line weight and spacing of moving lights carry the traffic pattern across the turning horizon. |
| #591 | `148c` | Mid-century limited animation | Playful | Studio | Locked | Gesture | Room | Build a sharp silhouette from a triangular jacket, tiny ankles and two long diagonals. Hold most of it still while a hand, a tail or a single glance delivers the beat. |
| #592 | `148d` | Chibi anime | Playful | Daylight | Follow | Release | Intimate | Put great weight in the head and almost none in the torso. Huge jewel eyes fold into a pair of brush curves on effort, impact and delight. |
| #598 | `150b` | Memphis Milano | Playful | Studio | Orbit | Reveal | Room | A clock balances on splayed red legs and a ball foot. Crooked black marks follow the printed laminate while larger black and white stripes turn through the arch. |
| #602 | `151b` | Early home-console 3D | Playful | Daylight | Track | Impact | Room | Blocky polygons carry small, sharply sampled textures. As the camera swings, the corners step across a coarse grid and the tiled floor bends along the triangle diagonals. |
| #616 | `154d` | Negative-space logo reveal | Elegant | Studio | Locked | Reveal | Intimate | The symbol appears in the last sliver of white ground between two blue castings. |
| #617 | `155a` | Industrial design marker sketch | Kinetic | Studio | Orbit | Turn | Intimate | Black ellipses run past a cobalt shell while broad marker strokes break into white paper at its crown. |
| #619 | `155c` | Schematic transit map | Playful | Studio | Overhead | Pursuit | Intimate | A yellow passenger changes lines at one white ring. At the next crossing, a raised blue track carries it right over the red. |
| #624 | `156d` | Isotype pictorial statistics | Playful | Studio | Locked | Balance | Room | Each small bird counts as one. A fixed pitch and unchanging scale let the viewer read a difference between rows by the number of occupied positions alone. |
| #625 | `157a` | Inflatable typography | Playful | Studio | Follow | Growth | Room | Two sheets of glossy red film swell from a shared outline. Broad white reflections replace the small, broken ones as pressure smooths the faces. A fine lip remains around every curve. |
| #626 | `157b` | Neumorphic controls | Quiet | Studio | Push in | Gesture | Macro | Make every part from the same pale material. The only sign of a change of state is a reversal of relief, followed by a shift in the temperature of the light. |
| #628 | `157d` | Long-shadow graphics | Playful | Daylight | Pull back | Reveal | Intimate | Tie a small, bright object to an oversized diagonal shadow. Reserve the strongest detail for the far end of that shadow, where an unexpected second image comes into focus. |
| #629 | `158a` | Wayfinding pictograms | Kinetic | Studio | Locked | Gesture | Room | Use a sign’s limited vocabulary to tell the whole story. Keep the figure, luggage and doorway white against blue, then spend one accent colour on the change of direction. |
| #630 | `158b` | Liquid motion graphics | Playful | Studio | Push in | Rupture | Macro | Use one uninterrupted glossy surface against an empty pale field. Let two large curves stretch a thin neck and give that neck a small shape of its own. |

## <a id="family-materials"></a>Họ Materials (60 hiệu ứng)

> **Đặc trưng:** Đặc tả chất liệu vật lý: gốm, đồng thau, thủy tinh mờ, vải, cao su, gỗ, kim loại xước hoặc bê tông kiến trúc.
>
> **Prompt công thức cho họ `Materials`:** *"Hãy gọi MCP `cine3d`: `search_style_presets(family=\"Materials\", limit=5)` và gợi ý 3 lựa chọn cho cảnh `<MÔ TẢ CẢNH>`; sau đó dùng `scaffold_short_film` khởi tạo với mã đã chọn (ví dụ `#1` — `Chased brass marquetry`), tùy biến vật liệu + `motion_rhai` theo `Gold bands travel from a streamlined engine into the ribs of a station.` và render thử frame kiểm tra."* 

| # | Mã | Tên phong cách | Mood | Ánh sáng | Camera | Chuyển động | Tỷ lệ | Dấu ấn thị giác (Signature) |
| ---: | --- | --- | --- | --- | --- | --- | --- | --- |
| #001 | `01a` | Chased brass marquetry | Elegant | Reflected | Pull back | Reveal | Room | Gold bands travel from a streamlined engine into the ribs of a station. |
| #002 | `02a` | Pulled amber | Kinetic | Studio | Track | Rupture | Macro | Glossy webs break down into fine threads between rough solids. |
| #007 | `07a` | Furnace halation | Kinetic | Emissive | Track | Impact | Room | Two blows leave a permanent change in a luminous billet. |
| #015 | `15a` | Gilt smalti | Mischievous | Firelight | Locked | Gesture | Intimate | A candle switches hundreds of little cheek highlights off and on. |
| #030 | `11b` | Broken gilt | Tense | Reflected | Track | Rupture | Macro | A gold point opens lacquered wood into curling feathered strips. |
| #031 | `02b` | Marbled crema | Elegant | Daylight | Overhead | Flow | Intimate | A moving source pushes earlier deposits into nested crescents. |
| #039 | `09c` | Gilded flower porcelain | Elegant | Studio | Pull back | Reveal | Intimate | A lid carries its reflected window light from vessel to headdress. |
| #045 | `11c` | Tooled saddle leather | Playful | Daylight | Follow | Impact | Intimate | Waxed stitches and brass eyelets turn a tossed horseshoe into saddlework. |
| #046 | `02c` | Sunlit cells | Awe | Transmitted | Push in | Reveal | Macro | A dark cut face becomes luminous as it turns into the light. |
| #053 | `05c` | Chitin interference | Playful | Daylight | Track | Release | Macro | The shell slides through spectral colours while the load flashes in discrete facets. |
| #056 | `02d` | Sugar and flame | Tender | Firelight | Track | Transformation | Macro | A travelling flame leaves a permanent brown trail on twisted ridges. |
| #057 | `09d` | Piped gingerbread | Tense | Sunset | Track | Pursuit | Landscape | Confectionery piping becomes a rolling mountain of snow. |
| #061 | `13d` | Lapis filigree | Tense | Reflected | Overhead | Turn | Macro | Two silk sails draw their near miss in gold wire across polished lapis. |
| #078 | `17d` | Combustion microscopy | Quiet | Firelight | Follow | Transformation | Macro | A granular red head ignites and remains legible as glowing cracks beneath smoke. |
| #097 | `36c` | Pierced terracotta | Dreamlike | Transmitted | Push in | Flow | Monumental | The hole pattern in a ceramic vessel breaks one light into a moving flood of bright ovals. |
| #117 | `52b` | Barefoot varnish | Mischievous | Reflected | Track | Pursuit | Room | A moving stripe of skylight disappears into a footprint and catches on the uneven meniscus. |
| #138 | `53a` | Tin concertina | Mischievous | Daylight | Push in | Rupture | Landscape | Alternating bands of reflected sky and soil break into crooked glints as the shell crushes from the top. |
| #146 | `38b` | Clay cane portraiture | Mischievous | Studio | Tilt | Release | Intimate | A seemingly plain block breaks into two matching portraits as the cut opens. |
| #148 | `68b` | Vacuum-formed theatre | Mischievous | Studio | Follow | Release | Intimate | A bright streak runs around the exact outline of a trapped toy and snaps backwards when the mould inverts. |
| #189 | `99d` | Contact print under suction | Elegant | Studio | Orbit | Reveal | Intimate | Milky pockets move independently of a gilded relief, leaving crisp chased lines wherever the film touches. |
| #200 | `25b` | Burnished graphite | Tense | Reflected | Orbit | Reveal | Street | A dark drawing flashes silver as the eye crosses the direction of the rubbed lead. |
| #222 | `56a` | Scarifier sunrise | Kinetic | Sunset | Track | Rupture | Street | A stripe vanishes under a toothed drum and climbs the conveyor as a stripe of individual broken faces. |
| #223 | `41a` | Eccentric wheel throwing | Playful | Studio | Push in | Transformation | Intimate | Soft window reflections break into bright stair steps around the grooves left by a moving pad. |
| #229 | `56b` | Rolling copper | Kinetic | Reflected | Orbit | Flow | Room | One straight strip light folds into several travelling pleats as a rough slab stretches into a thin ribbon. |
| #236 | `56c` | Bottling foam | Playful | Transmitted | Follow | Flow | Macro | Foam breaks into moving clumps on a rising amber jet that stays attached to two moving mouths. |
| #243 | `56d` | Concrete tide | Tense | Sunset | Tilt | Release | Intimate | Ropes of wet mortar draw out of the tread, then a shallow reflection preserves the last trace of the print. |
| #244 | `41d` | Combed slipware breakers | Playful | Studio | Track | Flow | Macro | A comb pulls stripes into feathered points that stay attached as the wet surface rolls past vertical. |
| #261 | `87b` | Two drums at dusk | Playful | Transmitted | Pull back | Collision | Intimate | Two membranes turn the sunset amber with branching red capillaries at the rims. |
| #266 | `102c` | Strain grid in gel | Playful | Transmitted | Orbit | Release | Macro | Bevelled checks visible through a rosy skin reveal different strains at the surface and in the core. |
| #272 | `42d` | Bugle bead rain | Mischievous | Reflected | Track | Release | Room | Changing the angle of a hollow bead turns a bright blue dash into a ring with a dark centre. |
| #273 | `102d` | Laminated failure | Tense | Chiaroscuro | Pull back | Rupture | Macro | Dark varnish parts to expose a pale advancing wedge of grain, hanging strands and torn veneer. |
| #295 | `73c` | Electrophoretic luggage tags | Mischievous | Daylight | Pull back | Transformation | Intimate | A slow granular inversion creeps over a fold while a faster mechanical decision becomes irreversible. |
| #296 | `88c` | Hopper salt | Elegant | Reflected | Push in | Growth | Microscopic | Hollow square steps multiply the reflected horizon into alternating warm and cool stripes. |
| #304 | `118d` | Stratified age | Tender | Chiaroscuro | Push in | Transformation | Intimate | The foot still gives under pressure as fractures in the fired shoulder close and leave fine gold seams. |
| #306 | `59a` | Sliding clay | Kinetic | Daylight | Follow | Impact | Macro | The amber spray leaves two narrow ridges and light rakes a herringbone hollow as the heel comes up. |
| #309 | `74a` | Lipstick relief | Tender | Studio | Push in | Impact | Macro | A dark print becomes a shallow velvet cavity with a real upturned edge. |
| #313 | `59b` | Arena snow | Kinetic | Reflected | Follow | Impact | Intimate | Two blades turn and the rink mirror breaks into dark tracks fringed by pale curls of ice. |
| #320 | `59c` | Foam quarry | Playful | Studio | Push in | Impact | Room | A deep hollow closes over a gymnast before one dark block rises and gives way between two white palms. |
| #323 | `74c` | Inlaid manicure | Elegant | Studio | Push in | Reveal | Macro | Two curved lacquer panels become a single iridescent insect when their foiled edges touch. |
| #328 | `44d` | Terrazzo fault line | Kinetic | Daylight | Follow | Rupture | Street | A bright chip at the edge of a polished slab turns the corner and shows a second cut through the same stone. |
| #342 ★ | `45b` | Korean inlaid celadon | Dreamlike | Reflected | Follow | Release | Intimate | A white figure with iron-dark details lifts out of blue-green glaze, revealing its own deeper green impression. |
| #357 | `105d` | Oil streaks on a hull | Elegant | Reflected | Track | Flow | Intimate | A bright, forked track in a wet surface makes the flow around a rising obstacle visible. |
| #365 | `76a` | Cellular running soles | Kinetic | Daylight | Track | Impact | Intimate | The road shows through open diamonds until the runner’s weight shuts the gaps. |
| #387 | `91d` | The bark remembers fire | Tense | Sunset | Track | Rupture | Intimate | Nearly vertical coal flakes peel back against the sweep of a bright, twisting grain. |
| #390 | `62a` | Blister mosaic | Awe | Backlit | Orbit | Growth | Intimate | One pressed blister feeds its neighbour before the smaller blisters lift into a single dome. |
| #393 | `77a` | Translucent candy electronics | Playful | Transmitted | Pull back | Flight | Intimate | A clear violet case turns the release mechanism into the most colourful part of the toy. |
| #397 | `62b` | Butter strata | Playful | Studio | Track | Rupture | Macro | A travelling cut exposes pale rippled edges beneath the glaze and turns brittle layers into a shower of flakes. |
| #400 | `77b` | Coaxial precision controls | Mischievous | Studio | Track | Turn | Macro | Sunburst highlights cross concentric metal grooves and break into tiny diamonds on the grip. |
| #404 | `62c` | Cloud in broth | Elegant | Transmitted | Follow | Flow | Macro | A pale fringe glows against amber folds, then rises through the glittering surface while a thin thread of broth drains away. |
| #407 | `77c` | Soft key monolith | Mischievous | Studio | Orbit | Impact | Macro | The rim of a soft key rolls outwards and lends its neighbours the force to throw a finger into the air. |
| #411 | `62d` | Kitchen thunder | Playful | Daylight | Pull back | Rupture | Macro | A glossy shell splits to expose rough cream lobes with chestnut crevices, then the whole heap pours through the light. |
| #421 | `78a` | Culinary colour sections | Playful | Studio | Tilt | Reveal | Macro | The dark crusts part to reveal almost mirrored colour bands, with a single pale bead breaking the symmetry. |
| #435 | `78c` | Suspended noodle calligraphy | Elegant | Studio | Pull back | Release | Macro | The black strand bundle reads as a brushstroke whose pale counterstroke lands in the soup. |
| #442 | `78d` | Staggered shear in pastry | Mischievous | Studio | Orbit | Release | Macro | Pastry slabs slide one after another. Cream stretches into tilted columns, still attached to the glossy layers above and below. |
| #443 | `93d` | Cliff chalk | Tense | Daylight | Follow | Balance | Landscape | Only the sliding contacts carve bright parallel scars into the rock. |
| #460 | `64c` | Spalling pier | Tense | Night | Pull back | Rupture | Street | A small pit spreads into a falling mass with pale aggregate along its edges and rusted reinforcement behind it. |
| #462 | `109c` | Viscous rope coiling | Playful | Studio | Tilt | Flow | Macro | A fixed feed makes the ribbon of hairpins pile vertically when the belt slows and spill over its divider as it speeds up. |
| #528 | `132d` | Functionalist industrial design | Quiet | Studio | Orbit | Turn | Intimate | A field of precise holes and a single graduated circle sit on one warm grey shell. Safety orange marks the switch and returns as a pinprick when power reaches the lamp. |
| #607 | `152c` | İznik underglaze ceramics | Elegant | Reflected | Orbit | Reveal | Room | A sweeping serrated saz leaf gathers a loose spray of tulips and carnations. Fine dark contours separate cobalt, turquoise and raised red slip on a creamy white ground. |
| #627 | `157c` | Turned wooden toys | Playful | Studio | Push in | Balance | Intimate | Let a few turned volumes and one spot of paint carry the character. Give the grain a direction through the solid and let the curved base dictate the movement. |

## <a id="family-painting"></a>Họ Painting (60 hiệu ứng)

> **Đặc trưng:** Cảm hứng hội họa màu nước, sơn dầu, mực tàu, bút vẽ thủ công với bảng màu nghệ thuật và hạt giấy/vải.
>
> **Prompt công thức cho họ `Painting`:** *"Hãy gọi MCP `cine3d`: `search_style_presets(family=\"Painting\", limit=5)` và gợi ý 3 lựa chọn cho cảnh `<MÔ TẢ CẢNH>`; sau đó dùng `scaffold_short_film` khởi tạo với mã đã chọn (ví dụ `#8` — `Sunlit impasto`), tùy biến vật liệu + `motion_rhai` theo `Raised oil ridges stay crisp under the flicker of translucent wings.` và render thử frame kiểm tra."* 

| # | Mã | Tên phong cách | Mood | Ánh sáng | Camera | Chuyển động | Tỷ lệ | Dấu ấn thị giác (Signature) |
| ---: | --- | --- | --- | --- | --- | --- | --- | --- |
| #008 | `08a` | Sunlit impasto | Playful | Daylight | Follow | Flight | Macro | Raised oil ridges stay crisp under the flicker of translucent wings. |
| #060 | `20a` | Umber glazes | Playful | Chiaroscuro | Push in | Gesture | Intimate | A moving shadow crosses a glazed portrait just before the model catches its source. |
| #064 | `08d` | Faceted gouache | Mischievous | Daylight | Track | Balance | Street | Broken indigo contours hold bright painted planes together through a leap. |
| #065 | `05d` | Red earth fresco | Tender | Sunset | Track | Gesture | Street | Oxide washes wrap around the folds of a moving animal. |
| #074 | `12d` | Sunblasted fresco | Tense | Daylight | Push in | Reveal | Landscape | Ochre dust consumes a white building in stages while blue shadows still describe its shape. |
| #076 | `18d` | Canopy gouache | Awe | Sunset | Push in | Rupture | Monumental | A painted stone portrait splits to frame a distant sunlit sanctuary. |
| #081 | `21a` | Split brush ink | Tense | Overcast | Follow | Turn | Landscape | Deep banks of black ink break into individual hairs at the end of each stroke. |
| #109 | `22a` | Rubbed charcoal | Tense | Chiaroscuro | Track | Impact | Intimate | A moving fist scrubs a face out of the paper a beat after the sitter ducks. |
| #115 ★ | `112a` | Watercolour storybook animation | Tender | Daylight | Track | Flight | Landscape | Pigment catches on the tooth of the paper and pools on the dark bank of each spreading wash. |
| #116 | `22b` | Palette knife swipes | Kinetic | Studio | Overhead | Flow | Room | The moving blade lays down thick ribbons of colour and slices an earlier one open. |
| #130 | `22d` | Wet dragged portrait | Dreamlike | Backlit | Push in | Release | Intimate | The fast brush of hair pulls a slowly recovering kink into the painted room. |
| #137 | `23a` | Hinged profile portrait | Mischievous | Studio | Push in | Reveal | Intimate | A cool frontal gaze and a warm profile meet at one suspicious eye. |
| #144 | `23b` | Radial street painting | Kinetic | Daylight | Follow | Pursuit | Street | An entire street rolls beneath the front wheel while the shopfronts open like a fan. |
| #151 | `23c` | Reverse perspective supper | Mischievous | Studio | Locked | Transformation | Room | Red table edges open into the distance and a bowl grows large enough to feed a giant. |
| #158 | `23d` | Shattered still life | Mischievous | Reflected | Pan | Collision | Room | Six elevations fracture a single table while a tumbling cork carries the eye across each break. |
| #165 | `24a` | Watercolour backruns | Playful | Daylight | Push in | Flow | Intimate | Clear blooms race up the cloth and pool blue pigment around their irregular margins. |
| #179 | `24c` | Combed floating ink | Elegant | Reflected | Orbit | Flow | Macro | An offset return stroke forks each ring of floating colour into a feathered chevron. |
| #186 | `24d` | Spirits in wet lacquer | Dreamlike | Night | Tilt | Impact | Macro | A violet splash breaks into opalescent windows as clear solvent corrals the colour into narrow borders. |
| #193 | `25a` | Three chalks on grey | Tender | Studio | Push in | Balance | Intimate | Sanguine builds the muscle, compressed black holds the loaded joint and white chalk catches each raised knuckle. |
| #207 | `25c` | Silverpoint on rose ground | Tender | Studio | Push in | Gesture | Macro | Silver lines deepen into shadow by circling a form again and again on a pale pink ground. |
| #214 | `25d` | Chisel charcoal | Awe | Backlit | Tilt | Rupture | Monumental | A compressed square edge and a powdery tail give each dark plane the weight of a dragged charcoal stick. |
| #248 ★ | `116d` | Hand-painted 3D animation | Mischievous | Chiaroscuro | Orbit | Turn | Room | Broad strokes bend around each cheek and sleeve, breaking into separate bristles on the feathers. |
| #249 ★ | `27a` | Impressionism | Tender | Daylight | Push in | Turn | Landscape | A butter-yellow shaft crosses lilac shadows and the same turning skirt breaks into horizontal touches underfoot. |
| #256 ★ | `27b` | Pointillism | Playful | Daylight | Push in | Gesture | Intimate | The afternoon sun leaves a face one orange touch at a time. |
| #263 ★ | `27c` | Post-Impressionism | Playful | Daylight | Follow | Flight | Landscape | Oil rises into spirals behind the horizon and shorter hooks that turn with the hound’s head. |
| #270 ★ | `27d` | Fauvism | Kinetic | Reflected | Track | Turn | Street | Vermilion and ultramarine clash at the wake, then the reflected arches turn into hooks cut apart by unpainted ground. |
| #333 ★ | `30a` | Renaissance | Awe | Daylight | Push in | Balance | Monumental | Converging arches pass the eye to two profiles modelled in the same softly joined passages of light. |
| #340 ★ | `30b` | Baroque chiaroscuro | Mischievous | Chiaroscuro | Push in | Release | Room | One diagonal of amber holds the eyes and the caught cuff together while two ivory dice fall through it. |
| #347 ★ | `30c` | Rococo | Playful | Daylight | Follow | Flight | Intimate | A shell opens into an S curve that passes through a floating sheet, the raised bow and a silk cuff. |
| #349 ★ | `45c` | Vietnamese lacquer painting | Mischievous | Studio | Push in | Release | Intimate | Pale fields of cracked eggshell emerge through red lacquer under a wet reflection that travels unbroken over the joins. |
| #354 ★ | `30d` | Romanticism | Awe | Backlit | Pull back | Flow | Landscape | A glove becomes a fleck of red against successive depths of luminous snow and blue stone. |
| #361 ★ | `31a` | Cubism | Mischievous | Daylight | Orbit | Unfold | Room | A single moustache joins the frontal eye to a profile while the keys turn through the plane of the café floor. |
| #382 ★ | `31d` | Futurism | Kinetic | Daylight | Track | Pursuit | Street | Rims cut gold crescents into the stands while the red rider’s knee opens and closes a fan of paint. |
| #389 ★ | `32a` | Northern Renaissance | Mischievous | Daylight | Track | Reveal | Room | A second view in polished brass rewards the same close scrutiny as the glint at the eye of the needle. |
| #396 ★ | `32b` | Dutch Golden Age still life | Elegant | Reflected | Locked | Balance | Intimate | Broad reflected shapes hold still while a little stroke of white passes from one moving surface to another. |
| #403 ★ | `32c` | Pre-Raphaelite | Tender | Daylight | Push in | Release | Intimate | The veins of the hawthorn and the loose ends of the cut plait each catch light through a fine layer of colour. |
| #410 ★ | `32d` | Symbolism | Eerie | Chiaroscuro | Tilt | Reveal | Intimate | A smile passes from the cheeks to the entire theatre and survives the expression that gave it meaning. |
| #431 | `33c` | Reflected colour painting | Playful | Reflected | Track | Reveal | Street | A travelling band of warm underlight shows who has noticed the approaching guest. |
| #438 | `33d` | Expanding penumbra wash | Dreamlike | Emissive | Push in | Growth | Room | Each finger grows a series of widening indigo tidelines as the palm nears the globe. |
| #445 ★ | `34a` | Expressionism | Mischievous | Chiaroscuro | Push in | Reveal | Room | The grimace travels through the room, bending doorposts and biting black strokes into acidic colour. |
| #452 ★ | `34b` | Abstract Expressionism | Kinetic | Studio | Overhead | Release | Room | A single thrust leaves an allover tangle of loaded, broken and almost dry lines. |
| #459 ★ | `34c` | Suprematism | Elegant | Studio | Track | Balance | Room | The white ground breaks apart beneath a long black diagonal and releases a square of vermilion. |
| #466 ★ | `34d` | Precisionism | Elegant | Daylight | Track | Flow | Monumental | One blade of blue shade crosses the curved silo walls and the moving curtain of grain. |
| #473 ★ | `35a` | Chinese ink wash painting | Dreamlike | Overcast | Tilt | Reveal | Landscape | Dark fibres split over the cliffs and vanish into blank paper, leaving a single quivering hem to measure the wind. |
| #475 ★ | `50a` | Hand-inked cel animation | Mischievous | Daylight | Push in | Gesture | Room | A dark line swells under the sleeping face, chases an elastic jaw and thins again along the lit crown. |
| #480 ★ | `35b` | Persian miniature painting | Playful | Daylight | Track | Flight | Room | Contrary views of patterned tile floors stack around one dark opening where the falling fruit stays easy to follow. |
| #487 ★ | `35c` | Kalighat painting | Mischievous | Daylight | Pull back | Release | Intimate | Sweeping black curves gain weight around a rounding belly while a narrow wash settles inside each stroke. |
| #489 ★ | `50c` | Cinematic anime | Tender | Daylight | Tilt | Gesture | Street | Motion stops at the face while the irises, hanging laundry and last lock of hair finish the thought. |
| #494 ★ | `35d` | Mexican muralism | Tense | Daylight | Push in | Release | Monumental | A bent horizon drives the pull through six closed hands and around a brass pulley into the sweep of a broken blade. |
| #515 | `129c` | Colour Field soak-stain | Elegant | Studio | Push in | Flow | Intimate | A large interval of bare cloth divides two expanses of colour. Their overlap makes a third field with a soft, irregular edge. |
| #519 | `130c` | Golden age animal cel animation | Playful | Daylight | Follow | Flight | Intimate | A clean ink contour swells under the jaw and thins over the brow. A springy silhouette with two tones of paint plays against soft woodland brushwork. |
| #542 | `136b` | Grisaille illusion painting | Elegant | Studio | Pull back | Turn | Room | A carved niche, a pale bird and their deep shadows all share a thin painted surface. A live visitor casts the one shadow that can leave the picture. |
| #543 | `136c` | American Tonalism | Quiet | Sunset | Push in | Flow | Landscape | Umbers and violets draw distant banks into the same soft air. One narrow passage of warm light and its broken reflection carry the eye. |
| #550 | `138b` | Painterly dramatic animation | Tense | Chiaroscuro | Push in | Reveal | Intimate | Set one fixed expression against a fragile, changing one. Drag broad bands of pigment across both faces and let the spotlight catch a few sharp edges of silver, wet skin and gold. |
| #577 | `145a` | Sculptural encaustic painting | Quiet | Reflected | Push in | Reveal | Macro | Pigment hangs at different depths beneath a translucent skin. A pass of heat clears the image and leaves a smoother path through the raised marks as the wax cools. |
| #579 | `145c` | Historiated initial | Playful | Reflected | Push in | Growth | Macro | A miniature story lives inside the first capital of the word. Gilded relief catches the light as the action spills over the ruled page and into the floral margin. |
| #593 | `149a` | Anime background painting | Awe | Daylight | Track | Flow | Landscape | Set hard little notes of roof glaze and dark wire against a broad painted sky. Let one bend of cloth register the same wind as the whole valley. |
| #606 | `152b` | Gond animal painting | Dreamlike | Daylight | Track | Growth | Intimate | Trains of seeds and short strokes follow each form. The same marks change scale and direction as the animal turns into a tree in leaf. |
| #608 | `152d` | Tingatinga enamel painting | Playful | Sunset | Track | Gesture | Intimate | Spotted black birds stand in clear profile against a wide smooth band of colour. Glossy wing marks, crown tips and bright round eyes carry the movement. |
| #610 | `153b` | Byzantine icon painting | Awe | Reflected | Push in | Unfold | Intimate | A solemn three-quarter face rises through bands of warm tempera. Lines of gold divide the vermilion feathers against a luminous, tooled ground. |

## <a id="family-nature"></a>Họ Nature (46 hiệu ứng)

> **Đặc trưng:** Thiên nhiên, nước chảy, sóng biển, gió, lá rơi, khói sương và địa hình hữu cơ.
>
> **Prompt công thức cho họ `Nature`:** *"Hãy gọi MCP `cine3d`: `search_style_presets(family=\"Nature\", limit=5)` và gợi ý 3 lựa chọn cho cảnh `<MÔ TẢ CẢNH>`; sau đó dùng `scaffold_short_film` khởi tạo với mã đã chọn (ví dụ `#5` — `Soot in the sun`), tùy biến vật liệu + `motion_rhai` theo `A flock draws a moving window around the hunter.` và render thử frame kiểm tra."* 

| # | Mã | Tên phong cách | Mood | Ánh sáng | Camera | Chuyển động | Tỷ lệ | Dấu ấn thị giác (Signature) |
| ---: | --- | --- | --- | --- | --- | --- | --- | --- |
| #005 | `05a` | Soot in the sun | Awe | Sunset | Pan | Flight | Landscape | A flock draws a moving window around the hunter. |
| #006 | `06a` | Orbital backlight | Awe | Daylight | Follow | Impact | Cosmic | A single shadow knits a rising moon to a sheet of tumbling ice. |
| #013 | `13a` | Pelagic silver | Kinetic | Underwater | Track | Pursuit | Landscape | Rolling flanks light up a corridor as thousands of fish bank. The flash travels with the school itself. |
| #028 | `13b` | Banded carnelian | Awe | Daylight | Pull back | Rupture | Landscape | Mineral stripes trace the original arch even as its blocks rotate into surf. |
| #043 | `18a` | Fluted moon silk | Dreamlike | Transmitted | Orbit | Unfold | Macro | Cool light runs along pleats as successive whorls turn towards the lens. |
| #062 | `11d` | Refracted blue | Tense | Underwater | Follow | Gesture | Intimate | One pattern of light reaches the descending swimmer and the marker below, even as they move apart. |
| #114 | `82a` | Breathing mosaic skin | Mischievous | Underwater | Orbit | Transformation | Intimate | A whole animal changes its pattern while tiny dark pores stay pinned to the folds. |
| #121 | `82b` | Transmitted venation | Playful | Transmitted | Track | Reveal | Macro | Related ribs and cell walls pass the same light through a leaf and its living double. |
| #128 | `82c` | Amber flight membranes | Awe | Backlit | Follow | Flight | Intimate | Thin patches flare amber between the dark folds as the animal opens into a glider. |
| #159 | `53d` | Awnings after rain | Playful | Reflected | Track | Flow | Street | A patch of reflected sky slips across striped canvas, curls off the edge and crushes the brim of a straw hat. |
| #170 | `84a` | Load-bearing silhouettes | Tense | Transmitted | Track | Balance | Macro | One procession bows beneath another, with both ranks visible as shadows through their cargo. |
| #184 | `84c` | A shield of turning bees | Tense | Daylight | Orbit | Turn | Macro | The same crowd changes from bronze stripes to a dark raised crescent as the sign of alarm passes. |
| #191 | `84d` | Low tide semaphore | Mischievous | Sunset | Track | Gesture | Intimate | A field of slim coral edges opens into ivory fans and repeats in the channels between mud banks. |
| #196 | `100a` | Catchment casting | Awe | Daylight | Track | Flow | Landscape | Blue water traces each laminated hillside before finding the single pass into a dry valley. |
| #198 | `85a` | A hanging slab of blue snow | Awe | Daylight | Track | Rupture | Landscape | A white slope tears open in stages and leaves turquoise layers suspended above the rubble. |
| #205 | `85b` | Black sand handwriting | Elegant | Sunset | Follow | Flow | Intimate | Dark grains stay behind in branching strokes while a pale rolling front works its way around buried rock. |
| #212 | `85c` | A glacier turns turtle | Awe | Transmitted | Follow | Turn | Monumental | A chalky spire dives beneath the waves and a luminous keel rises in its place, shedding water from each hollow. |
| #216 | `40d` | Split bamboo thunder | Tense | Sunset | Follow | Balance | Landscape | Two curling rims carry a dancer’s weight while the split runs down a hollow stem and stops at a swollen joint. |
| #219 | `85d` | The red bank peels | Tense | Daylight | Push in | Rupture | Intimate | One bronze shoot traces the fall of a clay bank as the rim tears from left to right and a web of roots catches it twice. |
| #226 | `86a` | Tendril springs | Elegant | Backlit | Orbit | Growth | Macro | A hook gains purchase and two opposing spirals turn a long strand into a short load-bearing spring. |
| #233 | `86b` | Piano of shadows | Playful | Daylight | Follow | Flight | Macro | Paired blades fold towards a tiny figure until their dark stripes meet across its face. |
| #240 | `86c` | Bamboo shedding its armour | Playful | Backlit | Follow | Rupture | Macro | A stack of pointed wrappers springs open in succession, separating a glossy growing core from its dry curled skin. |
| #247 | `86d` | Water in a desert rosette | Playful | Daylight | Overhead | Unfold | Macro | The first hint of green travels out from the flooded centre as hundreds of nested curls turn inside out. |
| #268 | `87c` | A moustache on the seabed | Playful | Underwater | Track | Reveal | Intimate | Individual ivory hairs turn into two dark folds as they wrap around the shell. |
| #275 | `87d` | Inches of moonlight | Mischievous | Night | Pull back | Unfold | Intimate | The same ivory marks that flicker among folded quills resolve into sweeping arcs when the animal bristles. |
| #282 | `88a` | Hair ice on black alder | Quiet | Backlit | Pull back | Growth | Macro | Hundreds of lit curves merge into a white lock that separates into individual threads at its tips. |
| #289 | `88b` | Travertine spillways | Awe | Daylight | Track | Flow | Landscape | A shelf grows into the old spillway and a chain of white basins turns blue downhill. |
| #331 | `89d` | Rain writes in dust | Quiet | Reflected | Pull back | Reveal | Intimate | The shape of a vanished animal becomes legible in the branches of an upside down tree. |
| #353 | `120c` | Knotted terrain | Awe | Sunset | Pull back | Transformation | Landscape | A pullback from the snowplough reveals a valley already tied in a knot. The road, rock and firs rise together. |
| #373 | `91b` | A hillside turns silver | Awe | Daylight | Track | Flow | Landscape | Hundreds of pale leaf backs turn together and make the path of the wind visible. |
| #394 | `92a` | Cold fire in the bow wave | Awe | Emissive | Overhead | Turn | Landscape | A few bright arcs at the fins linger and curl into a second image of the animal’s path. |
| #401 | `92b` | Sand wings | Kinetic | Underwater | Tilt | Release | Intimate | A pair of sand scrolls exposes a matching hollow where the swimmer had been. |
| #408 | `92c` | Baleen waterfalls | Awe | Sunset | Track | Flow | Monumental | A dark wall lifts out of the swell, then the water breaking into hundreds of pours reveals its fine internal structure. |
| #415 | `92d` | Sky cut from duckweed | Playful | Backlit | Track | Reveal | Intimate | Paddle strokes tear windows in a roof of leaves. Each gap briefly lights the water below. |
| #422 | `93a` | Sidewinder calligraphy | Tense | Sunset | Track | Flow | Intimate | Cool grooves stay behind the slowest parts of a body that seems to move all at once. |
| #436 | `93c` | A carpet against the grain | Tender | Backlit | Follow | Turn | Macro | A trail of wet shadow flanked by silver needles flips sides when the traveller returns. |
| #464 | `94c` | Night in the rotten log | Eerie | Emissive | Push in | Rupture | Macro | The amount of solid material left between the eye and a hidden network determines how suddenly the light appears. |
| #471 | `94d` | A fire crosses a grass sea | Tense | Firelight | Orbit | Flow | Landscape | An obstacle holds a thin outline of flame after a much wider front has swept through glowing grass. |
| #478 | `95a` | Frozen plumes | Awe | Transmitted | Push in | Transformation | Landscape | A white surge decelerates into a still pocket of air inside moving reflections. |
| #485 | `95b` | Tide marks above the desert | Awe | Daylight | Orbit | Reveal | Monumental | The lake leaves horizontal white lines that count its pauses across both ends of an emerging arch. |
| #492 | `95c` | A migrating river | Awe | Daylight | Overhead | Transformation | Landscape | Pale scrolls on the inside of a moving bend reveal the path the river took to cut itself off. |
| #493 | `125c` | Imprints in living grass | Dreamlike | Sunset | Follow | Flight | Landscape | A scrap of sunset takes the shape of a running animal wherever the stems bend aside. |
| #499 | `95d` | A roof of scarlet | Tender | Backlit | Tilt | Release | Intimate | The same red leaves make a roof twice, first in transmitted sunlight and then against broken reflections. |
| #518 | `130b` | Groomed fur in feature animation | Tender | Backlit | Push in | Gesture | Intimate | The eye travels first. A searching look moves the brow, then the ears, while the pale guard hairs on the moving silhouette catch the last sun. |
| #520 | `130d` | Layered plumage in feature animation | Tender | Sunset | Push in | Unfold | Intimate | The birds answer with their plumage. A travelling hinge motion opens a jeweled fan above each head, with smaller overlapping feathers following the bow down the neck. |
| #601 | `151a` | Low-poly landscape | Quiet | Daylight | Track | Reveal | Landscape | Large triangular planes carry a few decisive colours from the snow line down to the lake. Each plane holds a single shade while the light changes across the range. |

## <a id="family-architecture"></a>Họ Architecture (42 hiệu ứng)

> **Đặc trưng:** Không gian kiến trúc, sa bàn clay/linework, mặt đứng, lam chắn nắng, cầu thang, hình khối tối giản hoặc Art Deco.
>
> **Prompt công thức cho họ `Architecture`:** *"Hãy gọi MCP `cine3d`: `search_style_presets(family=\"Architecture\", limit=5)` và gợi ý 3 lựa chọn cho cảnh `<MÔ TẢ CẢNH>`; sau đó dùng `scaffold_short_film` khởi tạo với mã đã chọn (ví dụ `#20` — `Gilded civic relief`), tùy biến vật liệu + `motion_rhai` theo `Pairs of gilded trusses part to frame a growing bow.` và render thử frame kiểm tra."* 

| # | Mã | Tên phong cách | Mood | Ánh sáng | Camera | Chuyển động | Tỷ lệ | Dấu ấn thị giác (Signature) |
| ---: | --- | --- | --- | --- | --- | --- | --- | --- |
| #020 | `07b` | Gilded civic relief | Elegant | Daylight | Track | Reveal | Monumental | Pairs of gilded trusses part to frame a growing bow. |
| #023 | `14b` | Monumental letterpress | Kinetic | Backlit | Track | Collision | Monumental | Printed letterforms become heavy moving architecture. |
| #032 | `01b` | Limewash automata | Playful | Daylight | Track | Unfold | Street | A painted waterfront hinges open above its shattered reflection. |
| #038 | `06c` | Airbrushed railway poster | Awe | Backlit | Track | Reveal | Landscape | A familiar railway opens onto fields that climb the inside of a drum. |
| #120 ★ | `67b` | De Stijl | Playful | Daylight | Track | Flight | Room | A colour plane becomes the floor under four paws as the black lines keep running through the open corner. |
| #169 ★ | `69a` | Art Nouveau | Dreamlike | Night | Orbit | Unfold | Street | An iron whiplash rolls back on itself and opens a shell of luminous glass over the passenger. |
| #176 ★ | `69b` | Art Deco | Awe | Reflected | Pull back | Reveal | Monumental | An ascending terraced skyline splits into radial brass ranks that reach just as far down through black lacquer. |
| #187 | `54d` | City on a sling | Tense | Sunset | Track | Assembly | Monumental | The horizon twists between four moving points and straightens as the last corner seats. |
| #190 ★ | `69d` | Brutalism | Tense | Daylight | Follow | Flight | Monumental | One red figure measures the full weight of the staggered slabs as the near soffit swallows the dive. |
| #210 | `100c` | Contours of sunlight | Elegant | Daylight | Push in | Reveal | Street | Terraces of blue and amber on the stone show where a building will cost the square its winter light. |
| #262 | `117b` | Harmonic brickwork | Playful | Sunset | Follow | Release | Street | Tapering brick chimneys curl into different notes while their mortar gaps fan open. |
| #307 | `44a` | Dry stone coursing | Mischievous | Daylight | Pull back | Release | Intimate | A blade of daylight opens under an uneven bed and the weight passes to the next pair of stones. |
| #314 | `44b` | Ribbed vault centring | Tense | Daylight | Orbit | Balance | Monumental | The fan stays up where the timber has gone, with a dark rebate marking each block taking the load. |
| #315 | `104b` | Ruled brass throat | Awe | Sunset | Orbit | Turn | Monumental | A straight scarlet member appears to trace a curved shell because every glint is a real crossing with another straight rib. |
| #329 | `104d` | Dissection by shadow | Elegant | Daylight | Overhead | Transformation | Street | The dark space between solid tiled roofs changes from one tilted square to two smaller squares of the same combined area. |
| #332 | `119d` | Sunken mirror extensions | Dreamlike | Underwater | Push in | Growth | Street | A moonlit reflection grows into a neighbourhood with its own bedtime. |
| #335 ★ | `45a` | Islamic geometric pattern | Elegant | Daylight | Fly through | Assembly | Room | Raised crossings link ten brass bays around a sharp star of sunlight that lands intact on the floor. |
| #337 ★ | `75a` | Gothic | Awe | Transmitted | Fly through | Reveal | Monumental | A single vertical pull ties fluted stone, the lobes of a rose and a pendulum of bronze together. |
| #339 | `120a` | Pleated city distance | Kinetic | Daylight | Follow | Flight | Street | The whole streetscape contracts as its painted lines turn into straps and the car takes a shortcut over the roofs. |
| #344 ★ | `75b` | Streamline Moderne | Playful | Reflected | Track | Reveal | Room | The same long curves run round a café, across a polished dome and along the ship outside. |
| #346 | `120b` | Expanding airshaft | Awe | Night | Overhead | Collision | Room | Two nearby windows open onto a deep city shaft and a tiny domestic gesture takes on the scale of a street. |
| #351 ★ | `75c` | International Style glass architecture | Tender | Reflected | Track | Gesture | Street | A thin grid holds the reflected street and the lit interior in one uninterrupted plane. |
| #356 ★ | `45d` | Filipino capiz shell windows | Tender | Transmitted | Track | Reveal | Room | Each square of capiz carries its own fine oyster rings and cloudy pearl sheen. A moving shadow stays legible across the shifting lattice. |
| #358 ★ | `75d` | High-tech architecture | Kinetic | Backlit | Follow | Unfold | Monumental | Exposed cylinders and coloured service runs show how a whole illuminated wall becomes a roof. |
| #378 | `106c` | Tuned mass section | Tense | Overcast | Orbit | Balance | Monumental | A calm horizon exposes three different rhythms in the same tower, from the hanging weight to the crest of a wave. |
| #392 | `107a` | Queue architecture | Playful | Daylight | Track | Growth | Room | A bottleneck draws a rising wall in the plan of a station, then dismantles it one place at a time. |
| #395 | `122a` | Nested removals | Playful | Daylight | Orbit | Assembly | Street | A wheeled house passes through its own front door. As the camera swings into line the next crew comes into view. |
| #413 | `107d` | Sightline auditorium | Mischievous | Studio | Locked | Reveal | Room | From the back row, watch red velvet give way to pearl seat by seat as a lowering brim uncovers the singer. |
| #430 | `123b` | A skyline with a bite | Mischievous | Night | Handheld | Collision | Street | Paired blocks close like teeth, flashing through rows of windows on impact. One gold crown on each scale makes the correspondence readable. |
| #451 | `124a` | An auditorium of muscle | Mischievous | Chiaroscuro | Pull back | Release | Room | A rising ridge of chairs carries into the boards under the performer as the footlights and valance purse like lips. |
| #458 | `124b` | Sleepy masonry | Quiet | Backlit | Track | Gesture | Street | Coursed masonry closes like a lid over a row of diminishing tunnel lamps and cuts off their wet reflections. |
| #461 | `49c` | False-depth peepshow | Playful | Daylight | Push in | Reveal | Room | A shrinking vault makes a short walk feel impossibly deep until a pair of spectacles fills the doorway. |
| #465 | `124c` | Watchful gantries | Mischievous | Sunset | Follow | Pursuit | Street | The swing of the cranes reads as a collective turn of heads, then a single block and tackle tilts down to catch the intruder. |
| #472 | `124d` | Shivering colonnades | Dreamlike | Daylight | Pull back | Balance | Monumental | A ring of fluted legs bows out while their bases creep in and the ribbed roof nestles over them. |
| #477 | `80a` | Stadium seat choreography | Playful | Daylight | Push in | Reveal | Monumental | A field of white shells flips to scarlet and leaves a spiral with one conspicuous gap. |
| #491 | `80c` | Concert scrim architecture | Mischievous | Backlit | Push in | Reveal | Monumental | A solid striped wall turns transparent in stages and opens into four ranks of red and gold. |
| #498 | `80d` | Inflatable finish architecture | Mischievous | Daylight | Track | Collision | Street | A bright pennant bends back under a chequered arch. The checks crease around the tip and turn into diamonds on release. |
| #527 | `132c` | Isometric architectural cutaway | Playful | Daylight | Push in | Turn | Street | An open corner exposes two working levels at once. Mint architecture and striped yellow machinery frame the single vermilion object that passes between them. |
| #596 | `149d` | Japanese minimalism | Quiet | Transmitted | Track | Reveal | Room | A dark timber grid divides the pale light. As the centre opens, the garden becomes the largest composition in the room. |
| #597 | `150a` | Scandinavian interior design | Quiet | Daylight | Track | Balance | Room | A pale timber silhouette stands in a patch of window light. One dark woven accent connects the chair to the leaves across the room. |
| #599 | `150c` | Googie roadside architecture | Playful | Emissive | Track | Reveal | Street | A butterfly roof and raked supports turn the building itself into a roadside sign. The smaller fins on the approaching car pick up the same angle. |
| #600 | `150d` | White architectural model photography | Elegant | Studio | Orbit | Reveal | Intimate | The whole building sits on the exposed edge of a layered board. Card thickness, a fine handrail and the tree crowns establish its scale before the mechanism moves. |

## <a id="family-science"></a>Họ Science (41 hiệu ứng)

> **Đặc trưng:** Trực quan hóa vật lý, từ trường, quỹ đạo, sóng âm, cấu trúc phân tử, vi mô/vũ trụ.
>
> **Prompt công thức cho họ `Science`:** *"Hãy gọi MCP `cine3d`: `search_style_presets(family=\"Science\", limit=5)` và gợi ý 3 lựa chọn cho cảnh `<MÔ TẢ CẢNH>`; sau đó dùng `scaffold_short_film` khởi tạo với mã đã chọn (ví dụ `#25` — `Solar flux filaments`), tùy biến vật liệu + `motion_rhai` theo `Threads of light pinch together and shed a ring. Colour shows which way the plasma moves, and overlapping strands make the brightest knots.` và render thử frame kiểm tra."* 

| # | Mã | Tên phong cách | Mood | Ánh sáng | Camera | Chuyển động | Tỷ lệ | Dấu ấn thị giác (Signature) |
| ---: | --- | --- | --- | --- | --- | --- | --- | --- |
| #025 | `06b` | Solar flux filaments | Kinetic | False colour | Track | Release | Cosmic | Threads of light pinch together and shed a ring. Colour shows which way the plasma moves, and overlapping strands make the brightest knots. |
| #040 | `12c` | Thermal survey | Kinetic | False colour | Follow | Rupture | Landscape | A seam of white heat opens under purple crust before throwing cooling fragments into the air. |
| #052 | `07d` | Mineral radiography | Tense | Transmitted | Track | Rupture | Monumental | A stress pulse reveals machinery through a mineral wall. |
| #059 | `18b` | Interference stain | Quiet | Transmitted | Overhead | Rupture | Microscopic | A pale blue cell pinches apart under coloured relief with a thread still joining the halves. |
| #068 | `17b` | Crossed polarisers | Tense | Transmitted | Push in | Rupture | Macro | Stress bands crowd around holes and vanish when the load releases. |
| #069 | `18c` | Palladium micrograph | Awe | Chiaroscuro | Change focus | Release | Microscopic | Silver ridges roll back to release grains with dark cellular pits. |
| #105 | `96d` | Seismic relief | Awe | False colour | Track | Rupture | Landscape | Amber creases and blue hollows buckle a geological section as an explosion crosses the ridge. |
| #112 | `97a` | Swept clearance solids | Tense | Daylight | Orbit | Balance | Room | A stationary blue shell records the failed turn while the load finds another path through it. |
| #126 | `97c` | Time as altitude | Elegant | Reflected | Orbit | Turn | Room | Two blade marks climb through the roof of their duet, preserving the narrow instant of contact. |
| #133 | `97d` | Strip camera sculpture | Kinetic | Studio | Pull back | Flow | Intimate | The slit draws a solid record of speed that keeps moving after the wheel stops. |
| #140 | `98a` | Side-scan acoustic shadows | Eerie | False colour | Orbit | Reveal | Street | Gold echoes skim a black seabed and a second scan dismantles the long shadow of a tiny object. |
| #147 | `98b` | Confocal terraces | Mischievous | False colour | Push in | Reveal | Intimate | A slanted luminous section finds the inside of objects first and leaves thin fluorescent contours over their moving surfaces. |
| #154 | `98c` | Spectral baggage radiography | Mischievous | Transmitted | Push in | Collision | Intimate | Blue hardware stays visible through layers of translucent orange fabric, even while the case and its contents slide apart. |
| #161 | `98d` | Ultrasonic pulse echoes | Tense | False colour | Orbit | Rupture | Intimate | A branching silver echo eats a black gap into the bright return from the bottom of a loaded beam. |
| #182 | `99c` | Heat retained in stone | Awe | False colour | Overhead | Reveal | Intimate | A wet cloth opens a cool channel through the hot print, leaving glowing edges on either side. |
| #217 | `100d` | Unfolded fault atlas | Awe | Studio | Push in | Unfold | Landscape | An entire canyon opens on its survey marks and a blue seam in the cut face turns into running water. |
| #238 | `101c` | Ghost casing and solid air | Mischievous | Transmitted | Tilt | Release | Room | The mechanism is nearly transparent while its invisible working fluid has a pleated silhouette. |
| #245 | `101d` | Inside-out pipe drawing | Tense | Reflected | Follow | Unfold | Macro | The wall peels into a floor, carrying its pits, lamps and raised weld with it. |
| #252 | `102a` | Crush-cell section | Playful | Studio | Track | Collision | Intimate | A polished edge on every fold makes a moving front of crushed cells legible beside an almost still passenger. |
| #259 | `102b` | Granular force chains | Tense | False colour | Push in | Release | Macro | Hot struts grow between the neighbouring grains that actually carry the load, then die as those contacts part. |
| #276 | `117d` | Frost at the nodes | Dreamlike | Backlit | Pull back | Rupture | Room | An invisible note becomes a pair of hanging crystal shelves, complete with sixfold branches. |
| #294 | `103c` | Shadow moiré | Tense | Studio | Tilt | Rupture | Intimate | The view through fine wires turns a small height change into broad terraces of light. |
| #301 | `103d` | Speckle interferogram | Tense | Emissive | Push in | Rupture | Macro | A slowly travelling fringe breaks into a tight fan of dark arcs just ahead of a tear. |
| #322 | `104c` | Constant-width road | Playful | Studio | Track | Balance | Intimate | Three triangular hubs bob in counterpoint beneath the straight, level brass line of a loaded tray. |
| #336 | `105a` | Wind tunnel comb | Kinetic | Studio | Track | Flow | Room | Eleven parallel wisps keep their origins in view while the lower sheet rolls into a single coil. |
| #343 | `105b` | Magnetic compass carpet | Playful | Studio | Overhead | Turn | Intimate | Rigid little arrows turn a moving field into two legible whorls that suddenly become one. |
| #350 | `105c` | Dye lamellae | Elegant | Transmitted | Push in | Flow | Macro | Broad ribbons separate into fine translucent sheets and draw back into lines when the motion reverses. |
| #364 | `106a` | Nodal sand table | Quiet | Studio | Pull back | Transformation | Macro | Individual bright grains scatter across blue steel and collect in the quiet seams between waves. |
| #406 | `107c` | Gravity histogram | Playful | Studio | Pull back | Collision | Intimate | One striped obstruction turns a broad mound into two banks of individually countable brass rings. |
| #420 | `108a` | Stylus topography | Kinetic | Reflected | Follow | Impact | Microscopic | A calibrated section rises above a curved track and preserves the moment a probe loses contact. |
| #434 | `108c` | Selective photobleaching | Eerie | Emissive | Push in | Reveal | Microscopic | A rectangular patch heals everywhere except behind a folded barrier whose outline was previously invisible. |
| #448 | `109a` | Capillary staircase | Elegant | Transmitted | Push in | Growth | Macro | A row of curved red surfaces climbs together, settles into distinct levels and triggers a stain at the very last mouth. |
| #455 | `109b` | Hydraulic jump relief | Kinetic | Reflected | Tilt | Flow | Macro | A ring of white water separates a transparent disc from a deeper pool and reaches the lip just as the tray tips. |
| #483 | `110b` | Event camera chase | Mischievous | False colour | Overhead | Pursuit | Intimate | The spinning puck writes white and scarlet crescents, falls silent and leaves its blue reflection stranded under the open goal. |
| #490 | `110c` | Blind cane terrain | Tender | Emissive | Follow | Balance | Intimate | The staircase exists in luminous fragments exactly as far as the machine has touched. |
| #497 | `110d` | Binocular salvage | Playful | False colour | Orbit | Reveal | Intimate | Red and blue contours converge into a broken shell of triangular facets, with a second scan bringing the handle within reach. |
| #512 | `128d` | LiDAR point cloud | Kinetic | False colour | Follow | Reveal | Street | Curved rows of bright returns pick out the kerb, windows and spokes. Moving to one side exposes dark gaps where the scanner could not see. |
| #554 | `139b` | Lorenz strange attractor | Elegant | Emissive | Orbit | Flow | Cosmic | A single wandering orbit traces two luminous coils in space. The gaps between the turns tighten into fine bands, then open around a pair of dark eyes. |
| #561 | `141a` | Micro-CT slice stack | Awe | Transmitted | Pull back | Reveal | Macro | Grey sections accumulate into a translucent volume. A bright cutting plane travels from the outer wall to the spiral centre and turns face on to expose the chambers. |
| #562 | `141b` | Doppler velocity radar | Tense | False colour | Tilt | Flow | Landscape | A fan of luminous rays updates a dark range grid one bearing at a time. Inbound returns turn green and outbound returns turn red, exposing the two sides of a vortex. |
| #565 | `142a` | Spectral waterfall | Kinetic | Emissive | Orbit | Flow | Intimate | A bright orange frequency trace leaves a violet wake. The pitch bends once in the newest row and that bend travels backwards through a three-dimensional field of harmonics. |

## <a id="family-sculpture"></a>Họ Sculpture (39 hiệu ứng)

> **Đặc trưng:** Điêu khắc khối 3D, chạm khắc đá/gỗ/đất sét, cân bằng trọng lực và khối đặc-rỗng.
>
> **Prompt công thức cho họ `Sculpture`:** *"Hãy gọi MCP `cine3d`: `search_style_presets(family=\"Sculpture\", limit=5)` và gợi ý 3 lựa chọn cho cảnh `<MÔ TẢ CẢNH>`; sau đó dùng `scaffold_short_film` khởi tạo với mã đã chọn (ví dụ `#17` — `Attic red figure`), tùy biến vật liệu + `motion_rhai` theo `A painted sea leaves its pot with the ship still rowing across it.` và render thử frame kiểm tra."* 

| # | Mã | Tên phong cách | Mood | Ánh sáng | Camera | Chuyển động | Tỷ lệ | Dấu ấn thị giác (Signature) |
| ---: | --- | --- | --- | --- | --- | --- | --- | --- |
| #017 | `08b` | Attic red figure | Elegant | Studio | Push in | Transformation | Room | A painted sea leaves its pot with the ship still rowing across it. |
| #018 | `05b` | Chased silver | Tense | Chiaroscuro | Follow | Impact | Intimate | Thin silver highlights trace a coiled neck into a black pool. |
| #026 | `09b` | Marble tesserae | Mischievous | Daylight | Overhead | Pursuit | Room | A pavement picture lifts bodily from its own grout lines. |
| #041 | `14c` | Living pin screen | Playful | Studio | Pull back | Release | Macro | A continuous expression emerges from moving polished pin heads. |
| #047 | `16c` | Wicker and embers | Eerie | Firelight | Orbit | Rupture | Monumental | A woven face glows through its sockets before the mouth tears open. |
| #051 | `15d` | Venetian latticino | Playful | Daylight | Follow | Flight | Intimate | Coloured glass threads wind around a hat and reappear as the curls of its new owner. |
| #055 | `01d` | Wind-cut salt relief | Awe | Sunset | Fly through | Pursuit | Monumental | A carved palace steps over the lens and leaves powder suspended behind each sole. |
| #067 | `20b` | Fissured limestone | Mischievous | Emissive | Orbit | Rupture | Intimate | A branching incandescent fracture wakes a weathered stone head. |
| #087 | `111a` | Basalt shadow relief | Awe | Chiaroscuro | Push in | Turn | Monumental | An ordinary shadow rears up in black columns and throws a second shadow of its own. |
| #139 | `38a` | Sand roller casting | Playful | Sunset | Track | Release | Intimate | One profile sweeps into the wood and out of the sand as a fully rounded figure. |
| #153 | `38c` | Lost-wax bronze and refractory plaster | Awe | Firelight | Track | Rupture | Monumental | A chalk casing breaks into fluted cups whose grooves match the newly exposed bronze. |
| #160 | `38d` | Elastic mould over plaster | Mischievous | Studio | Pull back | Reveal | Intimate | A soft jacket turns inside out and carries away the expression of its rigid original. |
| #183 ★ | `69c` | Mid-century modernism | Playful | Daylight | Pull back | Balance | Room | A turquoise shell rolls beneath a long dog and a school of tapered wooden shapes swings out of reach. |
| #195 | `40a` | Steam-bent café furniture | Mischievous | Backlit | Track | Release | Room | The coiled chair frame stretches into a tug and springs across the floor in three diminishing hops. |
| #209 | `40c` | Greenwood ribbon carving | Mischievous | Chiaroscuro | Track | Transformation | Intimate | The same growth bands run through the cheek and its shaving as the curl unwinds into a taut strap and snaps back. |
| #225 ★ | `71a` | Arts and Crafts | Tender | Daylight | Fly through | Flight | Intimate | A repeating oak ornament breaks rank. Sunlight slips through the hole that its carved bird leaves behind. |
| #227 ★ | `116a` | Handcrafted low poly animation | Mischievous | Firelight | Orbit | Reveal | Room | Long reflections jump between broad silver planes while tiny angular knuckles keep a firm grip on the handle. |
| #230 | `41b` | Sgraffito in the round | Kinetic | Sunset | Follow | Pursuit | Macro | A bright cut runs between two ragged banks of the darker skin it has displaced. |
| #232 ★ | `71b` | Vienna Secession | Elegant | Studio | Push in | Unfold | Intimate | Curving branches carry the clock’s checks into the air. A border of black and white squares closes around an openwork laurel canopy. |
| #237 | `41c` | Coil-built stairwell | Awe | Daylight | Overhead | Assembly | Monumental | Each turn leaves a rounded lip hanging above a crease that darkens with depth. |
| #246 ★ | `71d` | Memphis design | Mischievous | Studio | Track | Balance | Room | An improbable stack of lilac steel, stripes and printed laminate visibly regains its balance under the weight of a fruit. |
| #274 | `72d` | Drafting tape coachwork | Elegant | Studio | Push in | Release | Intimate | The line that defined the silhouette becomes a black spiral inside the discarded clay. |
| #316 | `74b` | Pressed powder architecture | Playful | Studio | Push in | Transformation | Macro | A city of pressed colour disappears into the sweep and its avenues return in the lifted bristles. |
| #319 ★ | `29c` | Egyptian sunken relief | Mischievous | Chiaroscuro | Push in | Gesture | Monumental | A sliver of warm stone catches the light above a deep shadow inside each turning profile. |
| #321 | `44c` | Soapstone captive links | Tense | Sunset | Track | Release | Street | Pale veins and the flat marks of a cutter survive the bend where a solid blank becomes a loose chain. |
| #363 ★ | `46a` | Play-Doh stop motion | Playful | Daylight | Track | Transformation | Macro | A shallow dent survives a squash, turns the corner and becomes a little pocket of shadow in the new shape. |
| #367 | `121a` | Hollow antlers | Kinetic | Transmitted | Track | Pursuit | Landscape | The branching hollow left by a stag’s antlers runs ahead of him through a shelf of ice. |
| #398 ★ | `47b` | Chulucanas pottery | Mischievous | Chiaroscuro | Track | Reveal | Intimate | A brittle grey skin breaks away to expose warm clay bands inside smoke black pottery. The same soft glint crosses both colours. |
| #440 ★ | `48d` | Sand animation | Dreamlike | Transmitted | Tilt | Flow | Landscape | Black grains pile into a solid contour while the narrow furrows between them let the amber table shine through. |
| #454 | `49b` | Two-way louvre carving | Mischievous | Daylight | Orbit | Transformation | Street | The smile breaks into carved vertical slices before a second expression locks into place. |
| #502 | `126b` | Minimalist character animation | Playful | Studio | Locked | Gesture | Room | A single satin silhouette carries an entire reaction. The soft tip follows the belly into a bump and curls forward into a deep bow. |
| #513 | `129a` | Volumetric LED sculpture | Dreamlike | Emissive | Orbit | Flight | Room | An entire wingbeat travels through stationary rows of round lights. The same bulbs can become a feather, a splash and a patch of dark water. |
| #514 | `129b` | Pierced modernist sculpture | Quiet | Sunset | Push in | Turn | Monumental | The view through the hollow carries as much weight as the surrounding mass. Two changing rims finally enclose a single disk of light. |
| #544 | `136d` | Bent wire portraiture | Elegant | Studio | Push in | Turn | Intimate | Open wire bends describe a face at several depths. The same curves cast a second portrait with a different view of the ear, brow and cheek. |
| #545 | `137a` | Tidal land art | Quiet | Daylight | Overhead | Reveal | Landscape | Two arrangements of the same local material share a footprint. A natural change in water level makes the second one legible. |
| #546 | `137b` | Sculpted cartoon caricature | Mischievous | Studio | Push in | Gesture | Intimate | Hard wedges over tiny eyes give way to ballooning cheeks. The moustache overshoots the face on each change of direction. |
| #578 | `145b` | Haitian cut iron sculpture | Playful | Daylight | Orbit | Gesture | Intimate | Dark pierced foliage holds a raised metal bird. Bright punched marks catch the light directly while the open slots leave a second, softer pattern on the plaster. |
| #603 | `151c` | Grey clay render | Quiet | Studio | Orbit | Gesture | Intimate | One matte grey material covers every part of the sculpture. Soft light rakes across the relief and drops into the openings between the toes, eyelids and individual scales. |
| #609 | `153a` | Ayacucho retablo | Playful | Daylight | Orbit | Unfold | Intimate | A pair of flowered shutters frames a crowded little world in two registers. Bright bands of colour recur on the shelf edges, the skirts and the animals’ blankets. |

## <a id="family-print"></a>Họ Print (32 hiệu ứng)

> **Đặc trưng:** Kỹ thuật in khắc gỗ, in lưới (risograph/halftone), kiến tạo bố cục tương phản mạnh kiểu Constructivism.
>
> **Prompt công thức cho họ `Print`:** *"Hãy gọi MCP `cine3d`: `search_style_presets(family=\"Print\", limit=5)` và gợi ý 3 lựa chọn cho cảnh `<MÔ TẢ CẢNH>`; sau đó dùng `scaffold_short_film` khởi tạo với mã đã chọn (ví dụ `#36` — `Moonlit mezzotint`), tùy biến vật liệu + `motion_rhai` theo `A silver canopy turns to black ink as the wind carries it beyond the lamps.` và render thử frame kiểm tra."* 

| # | Mã | Tên phong cách | Mood | Ánh sáng | Camera | Chuyển động | Tỷ lệ | Dấu ấn thị giác (Signature) |
| ---: | --- | --- | --- | --- | --- | --- | --- | --- |
| #036 | `08c` | Moonlit mezzotint | Eerie | Night | Tilt | Release | Street | A silver canopy turns to black ink as the wind carries it beyond the lamps. |
| #123 | `22c` | Clocked colour proofs | Playful | Transmitted | Track | Turn | Street | Six cobalt impressions stack into dense ink when the scarlet traveller pauses. |
| #127 ★ | `67c` | Constructivism | Kinetic | Daylight | Pull back | Assembly | Monumental | A black letter seats between red girders while grainy silver figures haul on the diagonals. |
| #131 | `52d` | Laundry negative | Mischievous | Daylight | Pull back | Release | Intimate | A sharp rust impression stays in the weave while the raised outline beneath it slides away. |
| #141 | `68a` | Flexographic air pillows | Mischievous | Studio | Orbit | Rupture | Intimate | A halftone grin becomes a working seam, pulling the printed teeth apart as pressure builds. |
| #155 | `68c` | Tear strip illustration | Kinetic | Studio | Pull back | Rupture | Intimate | Two fist prints reverse direction as their ribbon folds back and live gloves take over the gesture. |
| #172 | `24b` | Lifted aquatint | Playful | Overcast | Follow | Release | Landscape | A rolling shiver strips connected islands of colour out of a finely pitted coat. |
| #175 | `99b` | Carbon transfer relief | Playful | Studio | Pull back | Impact | Macro | A single impact leaves a sequence of increasingly fragile impressions for the camera to compare. |
| #221 | `26a` | Swell cut engraving | Playful | Chiaroscuro | Pull back | Release | Room | Spindle cuts swell across rounded cheeks and gather into dark crossed stops beneath the lips. |
| #228 | `26b` | Drypoint burr | Tense | Sunset | Track | Flight | Intimate | Soft black ink gathers on one side of a hairline scratch and gives the turning fur its velvet edge. |
| #235 | `26c` | Open bite etching | Playful | Studio | Orbit | Reveal | Intimate | A pale wipe opens the centre of each acid bite and leaves broken banks of blue ink round its edges. |
| #242 | `26d` | Roulette engraving | Kinetic | Daylight | Push in | Balance | Intimate | Rows of punched diamonds curve around the rails and open into broader tracks under the swinging car. |
| #277 | `28a` | Monotype ghost pull | Tender | Studio | Orbit | Reveal | Room | A pale second impression holds the closed eye while the living animal wakes and turns to look. |
| #284 | `28b` | Blind embossed white | Playful | Studio | Follow | Impact | Intimate | The paper takes two sharp impressions from the same pads that reached up for the fly. |
| #291 | `28c` | Bridged stencil print | Kinetic | Studio | Overhead | Gesture | Intimate | Unprinted cuts turn corners and link the fingertips to a ladder of ivory across the keyboard. |
| #298 | `28d` | Grease lithograph | Mischievous | Daylight | Push in | Balance | Street | Dark seams gather around pale pools in the wash and waxy black strokes bear down wherever the weight falls. |
| #305 ★ | `29a` | Ukiyo-e woodblock printing | Playful | Sunset | Track | Turn | Landscape | Diagonal rain cuts through graded indigo water as the red canopy turns to show the black fan of ribs inside. |
| #326 ★ | `29d` | Brazilian cordel woodcut | Kinetic | Night | Orbit | Release | Street | A dense block of ink opens at the hip, revealing the referee between broad white gouges and the arc of a boot. |
| #417 | `33a` | Subtractive shadow printing | Tender | Backlit | Push in | Gesture | Street | Two inks find a third colour where their reaching hands meet. |
| #424 | `33b` | Cut light portraiture | Mischievous | Chiaroscuro | Push in | Gesture | Intimate | A moving slit of cream light makes a private signal of one eyelid. |
| #449 ★ | `79a` | Editorial halftone | Playful | Daylight | Track | Reveal | Street | A coarse screen opens a view through a canopy onto finer dots describing two faces. |
| #470 ★ | `79d` | Risograph | Tender | Studio | Orbit | Gesture | Intimate | Two spot inks make a violet pendant only where the pink drum covers the cobalt one. |
| #496 ★ | `50d` | Comic book animation | Kinetic | Chiaroscuro | Track | Impact | Room | Ink gathers at the barrel lip on impact, then a field of cyan dots turns beneath a lifted white shoe. |
| #511 | `128c` | Black ink stippling | Tender | Studio | Orbit | Gesture | Intimate | Small black dots scatter across the lit skin and crowd into the turning edge. White paper shines between the quills. |
| #516 | `129d` | Japanese gyotaku fish printing | Quiet | Studio | Track | Reveal | Intimate | The object and its reversed imprint meet at a rolling crease. Broad fields of black ink break into the fine repeated grain of scales and rays. |
| #526 | `132b` | Engineering blueprint | Kinetic | False colour | Locked | Turn | Intimate | Opaque white construction profiles sit over a cobalt grid. Fainter dashed bores, dot-dash centre lines and fine dimension arrows distinguish geometry that can only be measured or inferred. |
| #541 | `136a` | Botanical cyanotype | Quiet | Daylight | Overhead | Reveal | Intimate | Bare paper holds the pale branching forms of the specimen inside a brushy field of Prussian blue. A lifted tip leaves two different exposures. |
| #557 | `140a` | Editorial duotone | Playful | Studio | Orbit | Pursuit | Macro | Violet shadows and acid yellow light describe the entire photograph. The middle values carry fine relief right through the striped skin. |
| #576 | `144d` | Reduction linocut | Quiet | Daylight | Overhead | Reveal | Intimate | The printable surface shrinks as the image gains colour. A moon, a narrow beam and a line of surf survive because the block loses those areas before the darker passes. |
| #580 | `145d` | Polish theatre poster | Mischievous | Studio | Push in | Assembly | Macro | A single improbable object carries both the image and the lettering. Red brush marks, an almost solid black and the warm colour of the paper hold the whole picture together. |
| #594 | `149b` | Newspaper comic strip | Mischievous | Studio | Locked | Rupture | Intimate | Keep the setup, escalation and punch line visible together. Let the earlier characters glance towards the last panel when its action overtakes theirs. |
| #623 | `156c` | Gold foil stationery | Elegant | Reflected | Overhead | Reveal | Macro | The foil leaves a fine metallic impression in dark, textured stock. A moving bank of light passes along the gold while the paper holds its diffuse colour. |

## <a id="family-textile"></a>Họ Textile (26 hiệu ứng)

> **Đặc trưng:** Sợi dệt, nếp gấp vải, đan lát, chuyển động mềm theo gió hoặc lực căng.
>
> **Prompt công thức cho họ `Textile`:** *"Hãy gọi MCP `cine3d`: `search_style_presets(family=\"Textile\", limit=5)` và gợi ý 3 lựa chọn cho cảnh `<MÔ TẢ CẢNH>`; sau đó dùng `scaffold_short_film` khởi tạo với mã đã chọn (ví dụ `#10` — `Cable-knit relief`), tùy biến vật liệu + `motion_rhai` theo `A working zip opens a valley of pleated fabric.` và render thử frame kiểm tra."* 

| # | Mã | Tên phong cách | Mood | Ánh sáng | Camera | Chuyển động | Tỷ lệ | Dấu ấn thị giác (Signature) |
| ---: | --- | --- | --- | --- | --- | --- | --- | --- |
| #010 | `10a` | Cable-knit relief | Awe | Daylight | Pull back | Reveal | Landscape | A working zip opens a valley of pleated fabric. |
| #022 | `10b` | Silk on china | Elegant | Studio | Overhead | Assembly | Macro | A continuous stitch reunites a fractured embroidered picture. |
| #027 | `16b` | Moonlit brocade | Dreamlike | Transmitted | Tilt | Reveal | Street | Moonlight catches billowing embroidered hems before floating lanterns fill the gap. |
| #070 | `10d` | Airborne resist dye | Playful | Transmitted | Tilt | Transformation | Street | A flat printed fish becomes a hollow sleeve in a gust. |
| #111 | `37a` | Sheared velvet downhill | Kinetic | Studio | Follow | Flight | Intimate | Clipped velvet turns silver where the moving edge combs against the nap. |
| #118 | `37b` | Two-faced spangle cloth | Mischievous | Studio | Track | Reveal | Intimate | A running animal appears in the ivory backs of thousands of rocking sequins. |
| #125 | `37c` | Stuffed trapunto theatre | Playful | Studio | Track | Impact | Room | Puffs share a single cover, so a dent in one can erupt as the next pocket. |
| #132 | `37d` | Laddered silk stockings | Mischievous | Studio | Tilt | Release | Intimate | The knit opens one row at a time, leaving wavering threads stretched across a striped lining. |
| #135 | `82d` | The comb of winter | Tender | Daylight | Track | Release | Intimate | Pale loops stretch against straight dark locks and inherit the recoil of a second moving surface. |
| #145 | `53b` | Balloon cathedral | Awe | Transmitted | Push in | Unfold | Monumental | Slack stripes deepen where folds overlap, then separate into luminous vaults as the air takes the load. |
| #204 | `70b` | Ribbon ligatures | Elegant | Studio | Pull back | Transformation | Intimate | A strip of satin writes its thick strokes face on and its hairlines edge on. |
| #206 | `115b` | Gravity-stripped pattern | Mischievous | Studio | Tilt | Release | Room | A tailored pattern suddenly gains thickness, falls away and leaves a plain ivory suit underneath. |
| #220 | `115d` | Stolen depth | Mischievous | Chiaroscuro | Push in | Transformation | Intimate | A loop of cord runs between two coats. Every ridge stripped from the broad chest pads the smaller waist. |
| #251 | `42a` | Bobbin lace ballroom | Elegant | Studio | Orbit | Unfold | Room | Two ivory threads repeatedly trade highlights while the air between them opens into a floral window. |
| #258 | `42b` | Knotted rope architecture | Tense | Sunset | Track | Release | Street | A loaded canopy buckles row by row, with heavy knots marking where one hanging span gives way to the next. |
| #265 | `42c` | Weighted round braid | Tense | Sunset | Follow | Assembly | Landscape | Opposing spindles trade places at a tiny brass ring and leave a strand thick enough to take a dancer’s weight. |
| #293 ★ | `43c` | Korean jogakbo | Tender | Transmitted | Push in | Unfold | Intimate | Daylight pools in irregular scraps and deepens to a narrow dark ridge wherever two hems meet. |
| #312 ★ | `29b` | Javanese batik | Mischievous | Overcast | Follow | Impact | Street | Cream spirals with dotted spurs wind round the cloth, then open into long cream forks in the splash. |
| #327 | `59d` | Woven rebound | Kinetic | Backlit | Locked | Release | Intimate | The ceiling stays fixed as black threads rush towards the lens in two hollows beneath the landing. |
| #379 | `76c` | Segmented armour tailoring | Kinetic | Reflected | Push in | Gesture | Intimate | Bone white blocks fan apart to expose dark folds, swallowing a lime welt as the glove closes. |
| #391 ★ | `47a` | Ghanaian kente weaving | Playful | Daylight | Pull back | Release | Street | Striped warps run between stepped blocks of colour. Neighbouring diamonds slip past one another as the cloth pulls tight. |
| #405 ★ | `47c` | Hawaiian quilting | Tender | Daylight | Overhead | Reveal | Room | Red appliqué opens into eight matching lobes. Rows of hand stitching cast successively wider echoes of every scallop in cream batting. |
| #412 ★ | `47d` | Brazilian golden grass weaving | Mischievous | Studio | Track | Collision | Room | Parallel highlights run along fine golden stalks. Pale bindings duck into the gaps between successive turns. |
| #419 ★ | `48a` | Needle-felt stop motion | Playful | Backlit | Pull back | Rupture | Intimate | A thin halo catches on the ear and the same red fleece travels from the stool to the bow. |
| #437 | `123c` | Sympathetic embroidery | Playful | Sunset | Change focus | Transformation | Macro | As the little satin stitches bunch, the distant roof draws into a deep fluted rosette with its trim still attached. |
| #467 | `64d` | Quick change | Elegant | Studio | Pull back | Transformation | Room | Three loose panels crumple in the dressers’ hands while the singer’s turn opens a wheel of red satin. |

## <a id="family-surrealism"></a>Họ Surrealism (24 hiệu ứng)

> **Đặc trưng:** Siêu thực, biến hình phi trọng lực, ảo giác không gian và tỷ lệ bất ngờ.
>
> **Prompt công thức cho họ `Surrealism`:** *"Hãy gọi MCP `cine3d`: `search_style_presets(family=\"Surrealism\", limit=5)` và gợi ý 3 lựa chọn cho cảnh `<MÔ TẢ CẢNH>`; sau đó dùng `scaffold_short_film` khởi tạo với mã đã chọn (ví dụ `#14` — `Flock sculpture`), tùy biến vật liệu + `motion_rhai` theo `Hundreds of quick wingbeats describe one slow wingbeat.` và render thử frame kiểm tra."* 

| # | Mã | Tên phong cách | Mood | Ánh sáng | Camera | Chuyển động | Tỷ lệ | Dấu ấn thị giác (Signature) |
| ---: | --- | --- | --- | --- | --- | --- | --- | --- |
| #014 | `14a` | Flock sculpture | Awe | Daylight | Pull back | Assembly | Landscape | Hundreds of quick wingbeats describe one slow wingbeat. |
| #048 | `13c` | Ember stipple | Tense | Emissive | Follow | Pursuit | Intimate | A constellation of ember points holds the shape of a predator beside a cyan escape trail. |
| #049 | `16d` | Pearl aerostats | Dreamlike | Backlit | Track | Transformation | Landscape | An eclipse turns a pale airborne whale into a deep blue lantern. |
| #075 | `20c` | Corona discharge | Mischievous | Emissive | Push in | Collision | Intimate | A tiny spark between noses lifts two entire heads of hair. |
| #108 | `111d` | Liquid mirror harvest | Dreamlike | Reflected | Track | Flow | Street | The image in a wet floor piles up like liquid gold while the real tiles stay put. |
| #143 | `113a` | Vertical surf | Playful | Daylight | Pan | Flow | Street | A jet stays attached to the rising trunk, pinches into beads and falls into the vertical sea as gravity turns. |
| #150 | `113b` | Reversed suspension | Playful | Chiaroscuro | Push in | Gesture | Intimate | A single strand sags towards two different floors before it pulls the diners into a kiss. |
| #157 | `113c` | Gravity around corners | Kinetic | Daylight | Track | Turn | Street | A runaway piano stays planted on both wheelsets as the entire pavement curves skyward. |
| #164 | `113d` | Faceted gravity wells | Awe | Chiaroscuro | Push in | Flow | Intimate | A falling stream divides into three local falls and makes little screes on the undersides of crystals. |
| #178 | `114b` | Rooftop scale breach | Playful | Daylight | Follow | Reveal | Room | A scoop of pool water keeps its swimmers and carries them straight through a ceiling that becomes a table. |
| #192 | `114d` | Threshold miniatures | Tender | Daylight | Push in | Gesture | Intimate | An entire hillside slides beneath a door, small enough for a shepherd to use his crook as a chin scratcher. |
| #199 | `115a` | Migratory camouflage | Mischievous | Daylight | Follow | Transformation | Room | Black stripes peel from a passing flank and wind themselves around two trees while the pale undercoat keeps walking. |
| #269 | `117c` | Standing-wave parquet | Tender | Chiaroscuro | Orbit | Flow | Room | A gilt border buckles into mountains and still reads as one continuous band of inlay. |
| #283 | `118a` | Travelling seasons | Tender | Backlit | Track | Transformation | Landscape | A sliver of summer travels with the carriage while winter stands still on either side. |
| #297 | `118c` | Suspended cascade | Elegant | Chiaroscuro | Track | Release | Room | The room keeps moving around a suspended cascade and the falling objects find their places as the doors return. |
| #325 | `119c` | Tilting silver rooms | Playful | Reflected | Pull back | Release | Room | A cool reflected room tips up like a ramp and sends its furniture into warm lamplight. |
| #360 | `120d` | Pinched horizon | Dreamlike | Sunset | Push in | Balance | Landscape | The weight of a quilt changes the sky and a sunset comes to rest inside its stitched flower. |
| #374 | `121b` | Emptiness under pressure | Mischievous | Daylight | Pull back | Rupture | Street | A paving pattern stretches over a growing pocket of air and curls into a stone flower. |
| #375 ★ | `31c` | Surrealism | Eerie | Reflected | Pull back | Reveal | Macro | An amber eye opens inside the rubbed growth rings and the wood carries those same rings away across the lake. |
| #388 | `121d` | Dry cavities in motion | Tense | Daylight | Track | Pursuit | Room | An opening glides through the pool while the tiles and drain stay fixed at the bottom. |
| #402 | `122b` | Landscapes inside jaws | Eerie | Backlit | Push in | Reveal | Intimate | A cold muzzle frames a sunset, then another muzzle frames another sky before the smallest animal sneezes. |
| #423 | `123a` | Wrinkle transfer | Playful | Daylight | Tilt | Release | Landscape | The wrinkle and the breaker share a travelling edge while the cloth checks and the foam move quite differently. |
| #444 | `123d` | Paired armour | Tender | Sunset | Track | Transformation | Landscape | An animal and a building share the same defensive gesture, right down to the order in which the rim descends. |
| #479 | `125a` | Flour silhouettes | Tender | Firelight | Push in | Reveal | Intimate | A furrow of eyelashes and a mane of curved locks emerge as airborne flour catches, settles and slides off an invisible coat. |

## <a id="family-puppetry"></a>Họ Puppetry (23 hiệu ứng)

> **Đặc trưng:** Hoạt hình đồ vật/rối (stop-motion, object animation, Bauhaus), chuyển động khớp nối rõ rệt.
>
> **Prompt công thức cho họ `Puppetry`:** *"Hãy gọi MCP `cine3d`: `search_style_presets(family=\"Puppetry\", limit=5)` và gợi ý 3 lựa chọn cho cảnh `<MÔ TẢ CẢNH>`; sau đó dùng `scaffold_short_film` khởi tạo với mã đã chọn (ví dụ `#4` — `Thumbprint clay`), tùy biến vật liệu + `motion_rhai` theo `A soft pressed face holds still while tiny airborne spokes keep moving.` và render thử frame kiểm tra."* 

| # | Mã | Tên phong cách | Mood | Ánh sáng | Camera | Chuyển động | Tỷ lệ | Dấu ấn thị giác (Signature) |
| ---: | --- | --- | --- | --- | --- | --- | --- | --- |
| #004 | `04a` | Thumbprint clay | Playful | Daylight | Locked | Release | Intimate | A soft pressed face holds still while tiny airborne spokes keep moving. |
| #019 | `04b` | Folded brass automata | Mischievous | Studio | Locked | Release | Intimate | Bent metal feathers split a broad workshop reflection into moving slivers. |
| #029 | `04c` | Sourdough puppetry | Tender | Firelight | Pull back | Growth | Intimate | Flour islands break apart as a bread animal rises. |
| #037 | `04d` | Sheared mohair marionettes | Mischievous | Studio | Push in | Reveal | Intimate | A moving comb exchanges long curling fibre bundles for prickly dots. |
| #044 | `10c` | Velvet weather | Kinetic | Night | Push in | Flight | Room | A stage storm twists the theatre’s own fabric into a funnel. |
| #050 | `03d` | Corrugated theatre | Playful | Daylight | Push in | Release | Room | The same hollow packaging board makes masonry and a snapping jaw. |
| #083 | `36a` | Scrapyard shadow puppetry | Tense | Chiaroscuro | Track | Impact | Room | A swaying heap of rusty machinery comes into register for a single bite. |
| #103 | `51d` | Black velvet levitation | Mischievous | Chiaroscuro | Pull back | Reveal | Room | The patent toes keep catching light even when the operators behind them disappear into their costumes. |
| #113 ★ | `67a` | Bauhaus | Elegant | Studio | Orbit | Balance | Room | The dancer folds against the radius of a yellow wheel while a red semicircle opens and weights her shadow. |
| #129 ★ | `112c` | Object animation | Mischievous | Studio | Track | Gesture | Intimate | The silverware keeps its ordinary shapes as one pair of teaspoons learns to walk. |
| #167 | `39a` | Replacement faces in powder paint | Mischievous | Studio | Push in | Gesture | Intimate | Powdery cheek inserts change independently. One side of the face tries a smile several frames before the other joins in. |
| #174 | `39b` | Rod theatre in carved blackwood | Kinetic | Backlit | Track | Balance | Intimate | Each blade pulls a brass rod and every carved plane catches the light at a different instant. |
| #181 | `39c` | Handsewn glove grotesques | Playful | Studio | Pull back | Reveal | Intimate | A cloth mouth concertinas into its own cheeks and pulls the cuff taut behind it. |
| #188 | `39d` | Gravity string ballet | Tender | Studio | Follow | Balance | Intimate | One straight thread reveals which wrist is bearing the weight while the other strings open into loose curves. |
| #202 | `40b` | Kerf-cut plywood concertina | Mischievous | Daylight | Track | Pursuit | Room | A running wave fans the saw cuts apart on one side of a wooden puppet and presses them shut on the other. |
| #241 ★ | `116c` | Miniature diorama animation | Mischievous | Night | Change focus | Release | Macro | Focus runs from a chipped battlement to the sewn bear and stops at an exposed wire root. |
| #370 ★ | `46b` | Claymation | Mischievous | Studio | Tilt | Transformation | Intimate | A bulge travels through a clay figure in lumps, catching the light on a newly pressed edge with every shove. |
| #377 ★ | `46c` | Stop-motion puppetry | Mischievous | Studio | Track | Impact | Room | Mallets strike in little held poses while folded sleeves and feather plumes settle behind the armatures. |
| #384 ★ | `46d` | Replacement animation | Mischievous | Daylight | Orbit | Gesture | Intimate | The eyes stay still as a sequence of whole jaw plates changes the silhouette of the head in emphatic jumps. |
| #416 | `122d` | Palm-sized stage recursion | Tender | Chiaroscuro | Push in | Gesture | Intimate | A limp glove gains a wave. Each palm becomes a miniature proscenium where the gesture starts again. |
| #433 ★ | `48c` | 1930s rubber hose animation | Mischievous | Daylight | Follow | Release | Landscape | Unbroken black curves reverse direction on the beat while the gloves and shoes hang a fraction behind. |
| #532 | `133d` | Gothic stop-motion puppetry | Mischievous | Firelight | Push in | Reveal | Room | Pair an impossibly long silhouette with an exact little mechanical joke. Stage both in a skewed miniature room and hold the main puppet on twos while springs, teeth and flame move on ones. |
| #595 | `149c` | Preschool playdough animation | Playful | Studio | Pull back | Transformation | Macro | Build a toy from thumbed balls, thick rolls and pinched discs. Let a single bright lump change jobs through a press that a small child could imitate. |

## <a id="family-atmosphere"></a>Họ Atmosphere (16 hiệu ứng)

> **Đặc trưng:** Không khí, sương mù, bụi nắng (god rays), khói nhẹ và chuyển sắc bầu trời.
>
> **Prompt công thức cho họ `Atmosphere`:** *"Hãy gọi MCP `cine3d`: `search_style_presets(family=\"Atmosphere\", limit=5)` và gợi ý 3 lựa chọn cho cảnh `<MÔ TẢ CẢNH>`; sau đó dùng `scaffold_short_film` khởi tạo với mã đã chọn (ví dụ `#12` — `Glacial backlight`), tùy biến vật liệu + `motion_rhai` theo `A passing veil of snow clears to expose a backlit saddle.` và render thử frame kiểm tra."* 

| # | Mã | Tên phong cách | Mood | Ánh sáng | Camera | Chuyển động | Tỷ lệ | Dấu ấn thị giác (Signature) |
| ---: | --- | --- | --- | --- | --- | --- | --- | --- |
| #012 | `12a` | Glacial backlight | Awe | Backlit | Fly through | Reveal | Landscape | A passing veil of snow clears to expose a backlit saddle. |
| #058 | `19a` | Transonic telephoto | Kinetic | Backlit | Pan | Flight | Landscape | A passing aircraft writes its bank into two thinning threads of moisture. |
| #101 | `111c` | Two-colour shadow volumes | Tender | Night | Push in | Reveal | Street | A smoky animal takes shape where two differently coloured lamps lose sight of the same point. |
| #124 | `52c` | Steam graffiti | Mischievous | Reflected | Track | Reveal | Intimate | The face moves inside the glass while a secret drawing in the mist stays put. |
| #142 | `83a` | Diamond dust sundog | Awe | Backlit | Track | Reveal | Landscape | An arc with a red inner edge catches fire only where suspended ice passes through the right line of sight. |
| #149 | `83b` | Brocken spectre | Awe | Backlit | Track | Flight | Landscape | A second animal moves through a coloured glory cast on the cloud beyond the cliff. |
| #156 | `83c` | Lightning inside the shelf | Tense | Emissive | Locked | Reveal | Landscape | A dark lip of cloud rolls in front of a succession of electric blue chambers. |
| #163 | `83d` | Sunlight through moving lace | Awe | Sunset | Track | Reveal | Landscape | Bands of gold cross the valley floor and catch the same ripples that shimmer beneath the illuminated dust. |
| #177 | `84b` | Pulsed woodland illumination | Dreamlike | Emissive | Pull back | Reveal | Intimate | A distant answer becomes visible in the shapes it illuminates, from ribbed bark to broken reflections. |
| #213 | `115c` | Spun aerial perspective | Awe | Sunset | Track | Reveal | Landscape | Blue distance gathers as thread on a foreground spool while a hidden city comes into focus behind the moving comb. |
| #324 | `89c` | Virga over the badlands | Awe | Sunset | Track | Flow | Landscape | The high curtain deepens to purple while its lowest fibres turn gold and vanish above the ridge. |
| #362 | `61a` | Rotor curtain | Tense | Backlit | Tilt | Reveal | Landscape | A toroidal sand cloud swallows the aircraft but briefly leaves the nearer signal flags clear. |
| #369 | `61b` | Ballroom tide | Mischievous | Studio | Push in | Reveal | Room | A tide of white fog rolls off the stage in time to expose a flash of scarlet under the groom’s tails. |
| #383 | `61d` | Extraction dusk | Mischievous | Backlit | Push in | Reveal | Macro | Amber dust heaps up in six glowing ridges around a clear tunnel, framing a single turquoise eye. |
| #548 | `137d` | Luminous elemental animation | Tender | Emissive | Push in | Growth | Room | A cloud folds into a squint as its cool core brightens. The flower below opens and warms the cloud from underneath. |
| #587 | `147c` | Cloud tank effects photography | Awe | Daylight | Locked | Growth | Landscape | A live volume of suspended dye becomes a towering thunderhead. A separately lit miniature in front of the plume fixes the apparent scale. |

## <a id="family-paper"></a>Họ Paper (12 hiệu ứng)

> **Đặc trưng:** Giấy cắt lớp (papercraft/origami), gấp nếp phẳng chuyển thành khối 3D dưới ánh đèn studio.
>
> **Prompt công thức cho họ `Paper`:** *"Hãy gọi MCP `cine3d`: `search_style_presets(family=\"Paper\", limit=5)` và gợi ý 3 lựa chọn cho cảnh `<MÔ TẢ CẢNH>`; sau đó dùng `scaffold_short_film` khởi tạo với mã đã chọn (ví dụ `#3` — `Standing quillwork`), tùy biến vật liệu + `motion_rhai` theo `A shelf of coloured paper turns edge on and blooms into lace.` và render thử frame kiểm tra."* 

| # | Mã | Tên phong cách | Mood | Ánh sáng | Camera | Chuyển động | Tỷ lệ | Dấu ấn thị giác (Signature) |
| ---: | --- | --- | --- | --- | --- | --- | --- | --- |
| #003 | `03a` | Standing quillwork | Elegant | Studio | Pull back | Unfold | Intimate | A shelf of coloured paper turns edge on and blooms into lace. |
| #024 | `03b` | Fore-edge surfing | Awe | Backlit | Push in | Transformation | Intimate | A printed coastline climbs the inside of a breaking wave. |
| #035 | `03c` | Cane and candlelight | Tender | Night | Push in | Flow | Intimate | Light runs under ribbed tissue from a kiss to the tail. |
| #152 | `53c` | Breakaway paper | Playful | Backlit | Orbit | Rupture | Room | A tightening shadow turns into two fists, then the printed centre goes away with the intruder. |
| #279 ★ | `43a` | Japanese origami | Kinetic | Sunset | Follow | Flight | Street | A field of triangular points changes its silhouette as one connected sheet buckles under a passing load. |
| #286 ★ | `43b` | Mexican papel picado | Playful | Daylight | Follow | Impact | Intimate | The lace travelling over the peel matches the punched silhouettes of the fluttering tissue. |
| #300 ★ | `43d` | Chinese paper lantern making | Playful | Emissive | Follow | Unfold | Room | Hoops spread apart inside pools of glowing paper and crowd back together where a soft tip folds over. |
| #368 ★ | `31b` | Dada | Mischievous | Studio | Push in | Impact | Room | A tiny engraved man wraps his boss’s sleeve and a whole boot serves as a lapel beneath an enormous gear monocle. |
| #426 ★ | `48b` | Dimensional paper animation | Playful | Daylight | Orbit | Unfold | Room | Pale cut cores flash as the paper springs open and a single hard fold throws a moving shadow into the next. |
| #453 | `64b` | Peeling picture house | Tender | Night | Track | Reveal | Street | Curling strips of paste and wet fibres expose successive pairs of lovers until their shadows take over the wall. |
| #559 | `140c` | Gatefold magazine cover | Elegant | Studio | Orbit | Reveal | Intimate | Two semicircular cuts frame the bud. As the jacket opens they become matching scallops at the outer edges and the flower outgrows the original aperture. |
| #620 | `155d` | Folding carton mock-up | Elegant | Studio | Orbit | Assembly | Intimate | A printed net closes around its contents and a split citrus slice becomes one image across two faces. |
