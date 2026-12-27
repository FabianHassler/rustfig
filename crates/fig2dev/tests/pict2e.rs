#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! fig2dev's `pict2e` driver against output of the real fig2dev 3.2.9a
//! (the expected texts were written by `/opt/homebrew/bin/fig2dev -L
//! pict2e`).

mod pic_common;
mod tex_common;

use tex_common::{compare_with_fig2dev, run, HAND};

#[test]
fn dashed_polyline_with_arrows() {
    let body = r#"2 1 1 2 0 7 50 -1 -1 4.000 0 0 -1 1 1 4
	1 1 1.00 60.00 120.00
	2 1 1.00 60.00 120.00
	 600 600 1800 900 2400 2400 3000 2450
"#;
    let (out, msgs, exit) = run("pict2e", body, &[]).unwrap();
    assert_eq!(
        out,
        r#"\unitlength3947sp% 3946.9 sp = (1/1200) in
\begin{picture}(2444,1913)%(0,0)
\ifx\allinethickness\undefined
  \def\XFigeepicthickness#1{\relax}
\else
  \let\XFigeepicthickness\allinethickness
\fi
{\color{black}
\linethickness{15\unitlength}\XFigeepicthickness{15\unitlength}%\thicklines
\multiput(161,1856)(116.4,-29.1){9}{\line(58,-15){58}}
\polyline(1209,1594)(1222,1591)(1239,1548)
\multiput(1262,1492)(44.6,-111.4){13}{\line(11,-28){22}}
\multiput(1873,87)(119.6,-10){3}{\line(12,-1){60}}
\Line(2231,57)(2283,53)
\polygon*(2284,22)(2406,42)(2289,82)
\linethickness{7\unitlength}\XFigeepicthickness{7\unitlength}%\thinlines
\polygon(2284,22)(2406,42)(2289,82)
\polygon*(194,1879)(41,1886)(180,1821)(158,1857)
\polygon(194,1879)(41,1886)(180,1821)(158,1857)
}%
\end{picture}%
"#
    );
    let expected: &[&str] = &[];
    assert_eq!(msgs, expected);
    assert_eq!(exit, 0);
}

#[test]
fn dotted_filled_polygon() {
    let body = r#"2 3 2 1 4 7 50 -1 25 3.000 1 1 -1 0 0 5
	 600 600 1800 600 1200 1500 700 1300 600 600
"#;
    let (out, msgs, exit) = run("pict2e", body, &[]).unwrap();
    assert_eq!(
        out,
        r#"\unitlength3947sp% 3946.9 sp = (1/1200) in
\begin{picture}(1224,924)%(0,0)
\ifx\allinethickness\undefined
  \def\XFigeepicthickness#1{\relax}
\else
  \let\XFigeepicthickness\allinethickness
\fi
{\color[gray]{1.25}
\polygon*(12,912)(1212,912)(612,12)(112,212)
\color{red}
\linethickness{7\unitlength}\XFigeepicthickness{7\unitlength}%\thinlines
\roundcap%
\roundjoin%
\multiput(12,912)(60,-0){20}{\line(1,0){15}}
\multiput(1212,912)(-33.3,-49.9){18}{\line(-2,-3){8}}
\polyline(613,13)(612,12)(600,17)
\multiput(558,34)(-55.7,22.3){8}{\line(-7,3){14}}
\polyline(112,212)(112,212)(110,227)
\multiput(104,271)(-8.5,59.4){11}{\line(-2,15){2}}
}%
\buttcap%
\miterjoin%
\end{picture}%
"#
    );
    let expected: &[&str] = &[];
    assert_eq!(msgs, expected);
    assert_eq!(exit, 0);
}

#[test]
fn vectors_and_arrowheads() {
    let body = r#"2 1 0 1 0 7 50 -1 -1 0.000 0 0 -1 1 1 2
	1 1 1.00 60.00 120.00
	1 1 1.00 60.00 120.00
	 600 600 2400 1311
2 1 0 1 0 7 50 -1 -1 0.000 0 0 -1 1 0 2
	2 0 1.00 60.00 120.00
	 600 2000 600 3200
2 1 0 1 0 7 50 -1 -1 0.000 0 0 -1 0 1 3
	0 0 1.00 60.00 120.00
	 3000 600 3500 900 4100 600
3 0 1 1 0 7 50 -1 -1 4.000 0 1 1 4
	1 1 1.00 60.00 120.00
	1 1 1.00 60.00 120.00
	 3000 2000 3600 2600 4200 2000 4800 2600
	 0.000 1.000 1.000 0.000
"#;
    let (out, msgs, exit) = run("pict2e", body, &[]).unwrap();
    assert_eq!(
        out,
        r#"\unitlength3947sp% 3946.9 sp = (1/1200) in
\begin{picture}(4254,2624)%(0,0)
\ifx\allinethickness\undefined
  \def\XFigeepicthickness#1{\relax}
\else
  \let\XFigeepicthickness\allinethickness
\fi
{\color{black}
\linethickness{7\unitlength}\XFigeepicthickness{7\unitlength}%\thinlines
\Line(172,2561)(1712,1952)
\polygon*(1704,1923)(1827,1907)(1726,1979)
\polygon(1704,1923)(1827,1907)(1726,1979)
\polygon*(180,2590)(57,2606)(158,2534)
\polygon(180,2590)(57,2606)(158,2534)
\Line(42,1212)(42,155)
\polygon(12,182)(42,32)(72,182)(42,152)
\polyline(2459,2602)(2942,2312)(3542,2612)
\polyline(2544,2516)(2456,2603)(2575,2567)
\beveljoin%
\polyline(2546,1119)(2568,1099)(2591,1079)
\polyline(2636,1040)(2669,1013)(2683,1002)
\polyline(2729,964)(2737,958)(2770,934)(2778,928)
\polyline(2826,894)(2830,891)(2858,874)(2877,862)
\polyline(2931,836)(2933,835)(2956,826)(2978,820)(2988,818)
\polyline(3048,812)(3065,813)(3088,816)(3107,819)
\polyline(3165,835)(3185,842)(3210,851)(3221,856)
\polyline(3276,881)(3288,886)(3315,899)(3330,906)
\polyline(3384,932)(3396,938)(3422,950)(3439,958)
\polyline(3494,980)(3500,982)(3524,991)(3549,998)(3551,999)
\polyline(3610,1010)(3619,1011)(3642,1012)(3663,1011)(3670,1010)
\polyline(3729,998)(3751,989)(3775,979)(3784,974)
\polyline(3836,944)(3854,933)(3883,913)(3886,911)
\polyline(3934,875)(3947,866)(3981,839)(3981,839)
\polyline(4028,801)(4050,782)(4074,762)
\Line(4119,722)(4138,705)
\polygon*(4122,683)(4230,623)(4163,727)
\miterjoin%
\polygon(4122,683)(4230,623)(4163,727)
\polygon*(2562,1141)(2454,1201)(2521,1097)
\polygon(2562,1141)(2454,1201)(2521,1097)
}%
\end{picture}%
"#
    );
    let expected: &[&str] = &[];
    assert_eq!(msgs, expected);
    assert_eq!(exit, 0);
}

#[test]
fn latex_vectors() {
    let body = r#"2 1 0 1 0 7 50 -1 -1 0.000 0 0 -1 1 1 2
	1 1 1.00 60.00 120.00
	1 1 1.00 60.00 120.00
	 600 600 2400 1311
2 1 0 1 0 7 50 -1 -1 0.000 0 0 -1 1 0 2
	2 0 1.00 60.00 120.00
	 600 2000 600 3200
2 1 0 1 0 7 50 -1 -1 0.000 0 0 -1 0 1 3
	0 0 1.00 60.00 120.00
	 3000 600 3500 900 4100 600
3 0 1 1 0 7 50 -1 -1 4.000 0 1 1 4
	1 1 1.00 60.00 120.00
	1 1 1.00 60.00 120.00
	 3000 2000 3600 2600 4200 2000 4800 2600
	 0.000 1.000 1.000 0.000
"#;
    let (out, msgs, exit) = run("pict2e", body, &[('r', None)]).unwrap();
    assert_eq!(
        out,
        r#"\unitlength3947sp% 3946.9 sp = (1/1200) in
\begin{picture}(4254,2624)%(0,0)
\ifx\allinethickness\undefined
  \def\XFigeepicthickness#1{\relax}
\else
  \let\XFigeepicthickness\allinethickness
\fi
{\color{black}
\linethickness{7\unitlength}\XFigeepicthickness{7\unitlength}%\thinlines
\put(76,2599){\vector(883,-349){1766}}
\put(42,2612){\vector(-200,79){0}}%
\put(42,1212){\vector(0,-1){1200}}
\polyline(2473,2593)(2942,2312)(3542,2612)
\put(2442,2612){\vector(-5,3){0}}%
\beveljoin%
\polyline(2469,1187)(2470,1186)(2488,1170)(2511,1149)(2514,1147)
\polyline(2559,1107)(2568,1099)(2600,1071)(2604,1068)
\polyline(2650,1029)(2669,1013)(2696,991)
\polyline(2743,954)(2770,934)(2791,918)
\polyline(2841,884)(2858,874)(2884,858)(2892,854)
\polyline(2947,829)(2956,826)(2978,820)(3000,815)(3005,815)
\polyline(3065,813)(3088,816)(3112,820)(3124,823)
\polyline(3181,841)(3185,842)(3210,851)(3236,862)(3237,863)
\polyline(3292,888)(3315,899)(3342,912)(3346,914)
\polyline(3400,940)(3422,950)(3448,962)(3455,965)
\polyline(3511,986)(3524,991)(3549,998)(3568,1003)
\polyline(3627,1011)(3642,1012)(3663,1011)(3684,1009)(3687,1008)
\polyline(3745,991)(3751,989)(3775,979)(3799,966)
\polyline(3850,935)(3854,933)(3883,913)(3899,901)
\polyline(3948,865)(3981,839)(3995,828)
\polyline(4041,790)(4050,782)(4084,753)(4087,751)
\polyline(4132,711)(4146,698)(4173,675)(4177,672)
\put(4242,612){\vector(14,-13){0}}%
\put(2442,1212){\vector(-14,13){0}}%
}%
\miterjoin%
\end{picture}%
"#
    );
    let expected: &[&str] = &[];
    assert_eq!(msgs, expected);
    assert_eq!(exit, 0);
}

#[test]
fn colors_points_pictures_texts() {
    let body = r#"0 32 #c08040
2 1 0 2 32 7 50 -1 -1 0.000 0 0 -1 1 0 2
	0 0 1.00 60.00 120.00
	 600 600 2400 1300
2 1 0 2 0 7 50 -1 -1 0.000 0 0 -1 1 1 2
	1 1 1.00 60.00 120.00
	1 1 1.00 60.00 120.00
	 600 2000 2400 2000
2 1 0 4 0 7 50 -1 -1 0.000 0 1 -1 0 0 1
	 3000 3000
2 1 0 4 0 7 50 -1 -1 0.000 0 2 -1 0 0 1
	 3500 3000
2 2 0 1 32 32 50 -1 12 0.000 0 0 -1 0 0 5
	 600 3000 1800 3000 1800 3600 600 3600 600 3000
2 3 0 1 0 0 50 -1 30 0.000 0 0 -1 0 0 4
	 2000 3000 2600 3000 2300 3500 2000 3000
2 5 0 1 0 -1 50 -1 -1 0.000 0 0 -1 0 0 5
	0 pic.eps
	 4000 600 5200 600 5200 1500 4000 1500 4000 600
2 5 0 1 0 -1 50 -1 -1 0.000 0 0 -1 0 0 5
	1 dir/pic.png
	 4000 2000 4000 2900 5200 2900 5200 2000 4000 2000
4 1 32 50 -1 0 12 0.5236 4 135 450 1200 4400 a_b {x}\001
4 2 0 50 -1 -1 10 0.0000 6 135 450 2400 4800 $\\alpha$\001
"#;
    let (out, msgs, exit) = run("pict2e", body, &[]).unwrap();
    assert_eq!(
        out,
        r#"\unitlength3947sp% 3946.9 sp = (1/1200) in
\begin{picture}(4622,4277)%(0,0)
\ifx\allinethickness\undefined
  \def\XFigeepicthickness#1{\relax}
\else
  \let\XFigeepicthickness\allinethickness
\fi
{\color[rgb]{0.753,0.502,0.251}
\linethickness{15\unitlength}\XFigeepicthickness{15\unitlength}%\thicklines
\Line(22,4255)(1804,3562)
\linethickness{7\unitlength}\XFigeepicthickness{7\unitlength}%\thinlines
\polyline(1706,3632)(1807,3561)(1684,3577)
\color{black}
\linethickness{15\unitlength}\XFigeepicthickness{15\unitlength}%\thicklines
\Line(161,2855)(1683,2855)
\polygon*(1686,2825)(1806,2855)(1686,2885)
\linethickness{7\unitlength}\XFigeepicthickness{7\unitlength}%\thinlines
\polygon(1686,2825)(1806,2855)(1686,2885)
\polygon*(158,2885)(38,2855)(158,2825)
\polygon(158,2885)(38,2855)(158,2825)
\linethickness{45\unitlength}\XFigeepicthickness{45\unitlength}%
\roundcap%
\Line(2422,1855)(2422,1855)%
\buttcap%
\Line(2900,1855)(2945,1855)%
\color[rgb]{0.452,0.301,0.151}
\polygon*(22,1855)(1222,1855)(1222,1255)(22,1255)
\color[rgb]{0.753,0.502,0.251}
\linethickness{7\unitlength}\XFigeepicthickness{7\unitlength}%\thinlines
\polygon(22,1855)(1222,1855)(1222,1255)(22,1255)
\color[gray]{0.5}
\polygon*(1422,1855)(2022,1855)(1722,1355)
\color{black}
\polygon(1422,1855)(2022,1855)(1722,1355)
\put(3422,3355){\resizebox{1200\unitlength}{900\unitlength}{\includegraphics{pic.eps}}}
\put(4622,1955){\rotatebox{90}{\smash{\rlap{\resizebox*{-900\unitlength}{1200\unitlength}{\includegraphics{dir/pic.png}}}}}}
\color[rgb]{0.753,0.502,0.251}
\put(622,455){\rotatebox{30.0}{\makebox(0,0)[b]{\smash{\fontsize{12}{14.4}\usefont{T1}{ptm}{m}{n}a\_b\ \{x\}}}}}
\color{black}
\put(1822,55){\makebox(0,0)[rb]{\smash{\fontsize{10}{12}\usefont{T1}{ptm}{m}{n}$\alpha$}}}
}%
\end{picture}%
"#
    );
    let expected: &[&str] = &[];
    assert_eq!(msgs, expected);
    assert_eq!(exit, 0);
}

#[test]
fn dashed_arcs_and_wedges() {
    let body = r#"5 1 1 2 0 7 50 -1 -1 4.000 0 0 1 1 1800.000 1800.000 900 1800 1800 2700 2700 1800
	1 1 1.00 60.00 120.00
	3 1 1.00 60.00 120.00
5 2 2 1 4 7 50 -1 20 3.000 0 0 0 0 4800.000 1800.000 5700 1800 4800 900 3900 1800
5 1 3 2 0 7 50 -1 -1 5.000 0 0 0 0 1800.000 4800.000 1000 4500 1800 4000 2600 4500
5 1 1 1 0 7 50 -1 -1 4.000 0 0 1 0 4800.000 4800.000 4000 4800 4800 5600 5600 4800
	1 1 1.00 60.00 120.00
"#;
    let (out, msgs, exit) = run("pict2e", body, &[]).unwrap();
    assert_eq!(
        out,
        r#"\unitlength3947sp% 3946.9 sp = (1/1200) in
\begin{picture}(4846,4724)%(0,0)
\ifx\allinethickness\undefined
  \def\XFigeepicthickness#1{\relax}
\else
  \let\XFigeepicthickness\allinethickness
\fi
{\color{black}
\linethickness{15\unitlength}\XFigeepicthickness{15\unitlength}%\thicklines
\polyline(46,3936)(50,3961)(56,3988)(58,3995)
\polyline(72,4053)(77,4070)(87,4097)(92,4110)
\polyline(113,4166)(119,4178)(132,4205)(139,4220)
\polyline(168,4273)(172,4280)(187,4304)(199,4324)
\polyline(235,4372)(249,4390)(266,4409)(273,4418)
\polyline(315,4461)(317,4463)(336,4480)(356,4496)(361,4500)
\polyline(408,4536)(418,4543)(441,4558)(458,4569)
\polyline(511,4599)(515,4601)(541,4614)(564,4626)
\polyline(620,4649)(620,4649)(648,4658)(675,4667)(677,4667)
\polyline(734,4685)(757,4689)(784,4695)(793,4696)
\polyline(852,4705)(862,4706)(887,4708)(912,4709)(912,4709)
\polyline(972,4708)(987,4707)(1012,4706)(1032,4704)
\polyline(1091,4695)(1117,4689)(1144,4683)(1150,4682)
\polyline(1207,4665)(1226,4658)(1254,4648)(1264,4644)
\polyline(1319,4620)(1334,4613)(1360,4601)(1372,4594)
\polyline(1424,4564)(1433,4558)(1456,4544)(1474,4531)
\polyline(1521,4494)(1538,4479)(1557,4463)(1566,4454)
\polyline(1608,4410)(1609,4409)(1625,4389)(1642,4369)(1646,4364)
\polyline(1680,4315)(1687,4304)(1702,4281)(1712,4264)
\polyline(1740,4211)(1743,4204)(1756,4178)(1765,4157)
\polyline(1786,4100)(1787,4097)(1796,4070)(1805,4043)
\polyline(1819,3985)(1824,3961)\polygon*(1804,3943)(1838,3824)(1864,3945)
\linethickness{7\unitlength}\XFigeepicthickness{7\unitlength}%\thinlines
\polygon(1804,3943)(1838,3824)(1864,3945)
\polygon*(12,3912)(36,3820)(72,3908)(44,3940)
\polygon(12,3912)(36,3820)(72,3908)(44,3940)
\color{white}
\circlearc[1]{3937}{3808}{900}{360.00}{180.00}\lineto(3937,3808)\closepath\fillpath
\color{red}
\multiput(3937,3808)(60,-0){15}{\line(1,0){15}}
\polyline(4837,3808)(4839,3808)(4838,3795)
\Line(4836,3750)(4835,3735)
\polyline(4829,3690)(4828,3681)(4827,3676)
\polyline(4819,3631)(4818,3628)(4816,3617)
\Line(4805,3573)(4801,3559)
\Line(4786,3516)(4781,3502)
\Line(4765,3460)(4759,3446)
\Line(4740,3406)(4734,3392)
\Line(4712,3353)(4704,3340)
\polyline(4681,3301)(4673,3289)(4673,3289)
\polyline(4646,3253)(4641,3247)(4636,3241)
\Line(4607,3206)(4597,3195)
\polyline(4567,3163)(4557,3153)(4556,3152)
\polyline(4522,3123)(4518,3120)(4510,3113)
\Line(4475,3086)(4463,3078)
\Line(4425,3053)(4412,3045)
\Line(4373,3022)(4360,3015)
\polyline(4319,2995)(4307,2989)(4306,2989)
\polyline(4264,2971)(4254,2967)(4250,2966)
\polyline(4208,2952)(4199,2949)(4193,2947)
\polyline(4150,2934)(4144,2932)(4136,2930)
\polyline(4092,2921)(4090,2921)(4077,2919)
\Line(4032,2912)(4017,2910)
\polyline(3973,2907)(3962,2907)(3958,2907)
\polyline(3913,2907)(3912,2907)(3898,2908)
\Line(3853,2911)(3838,2913)
\polyline(3793,2920)(3784,2921)(3779,2922)
\polyline(3735,2932)(3730,2933)(3720,2936)
\polyline(3677,2948)(3675,2948)(3663,2953)
\polyline(3620,2968)(3620,2968)(3606,2973)
\Line(3565,2991)(3551,2998)
\Line(3511,3017)(3498,3024)
\Line(3459,3047)(3446,3055)
\Line(3408,3079)(3396,3088)
\polyline(3361,3116)(3355,3120)(3349,3125)
\Line(3315,3155)(3304,3166)
\polyline(3273,3198)(3265,3207)(3263,3209)
\polyline(3235,3244)(3232,3247)(3226,3255)
\Line(3200,3292)(3192,3305)
\Line(3168,3343)(3161,3356)
\Line(3139,3396)(3132,3409)
\Line(3113,3450)(3107,3464)
\polyline(3091,3506)(3087,3519)(3087,3520)
\polyline(3073,3563)(3069,3574)(3068,3577)
\polyline(3057,3621)(3056,3628)(3054,3635)
\polyline(3046,3679)(3046,3681)(3044,3694)
\Line(3039,3739)(3038,3754)
\polyline(3035,3799)(3035,3808)(3041,3808)
\multiput(3086,3808)(60,-0){14}{\line(1,0){15}}
\Line(3926,3808)(3937,3808)
\color{black}
\linethickness{15\unitlength}\XFigeepicthickness{15\unitlength}%\thicklines
\polyline(135,1109)(145,1132)(156,1155)(166,1177)
\Line(183,1211)(190,1224)
\polyline(210,1257)(222,1275)(239,1298)(254,1318)
\Line(277,1348)(287,1359)
\polyline(312,1388)(314,1390)(335,1412)(356,1432)(365,1440)
\polyline(394,1465)(400,1471)(405,1475)
\polyline(435,1499)(446,1507)(468,1522)(491,1537)(497,1541)
\polyline(530,1560)(537,1564)(543,1567)
\polyline(577,1584)(582,1587)(606,1597)(630,1607)(646,1613)
\Line(682,1625)(697,1629)
\polyline(734,1638)(761,1643)(789,1648)(807,1651)
\polyline(845,1655)(848,1655)(860,1656)
\polyline(898,1659)(908,1659)(938,1661)(968,1660)(973,1660)
\Line(1011,1658)(1026,1657)
\polyline(1064,1653)(1083,1650)(1110,1644)(1137,1639)
\polyline(1174,1630)(1188,1626)(1189,1626)
\polyline(1225,1614)(1238,1610)(1261,1600)(1284,1589)(1294,1585)
\polyline(1328,1568)(1332,1566)(1341,1561)
\polyline(1374,1542)(1379,1539)(1404,1523)(1427,1506)(1436,1500)
\polyline(1466,1477)(1474,1471)(1478,1468)
\polyline(1506,1442)(1519,1431)(1541,1410)(1560,1390)
\Line(1585,1361)(1595,1350)
\polyline(1620,1322)(1636,1299)(1651,1277)(1662,1260)
\Line(1682,1227)(1689,1214)
\polyline(1707,1180)(1716,1163)(1726,1139)(1736,1115)(1737,1112)
\linethickness{7\unitlength}\XFigeepicthickness{7\unitlength}%\thinlines
\polyline(3135,808)(3136,832)(3137,856)(3137,868)
\polyline(3145,927)(3146,931)(3150,956)(3156,982)(3157,986)
\polyline(3174,1044)(3179,1061)(3189,1088)(3194,1100)
\polyline(3218,1155)(3222,1165)(3235,1189)(3245,1209)
\polyline(3277,1260)(3291,1281)(3306,1301)(3312,1308)
\polyline(3350,1354)(3353,1357)(3370,1375)(3388,1392)(3393,1396)
\polyline(3439,1435)(3444,1439)(3464,1454)(3486,1469)(3487,1470)
\polyline(3539,1501)(3555,1510)(3580,1523)(3592,1529)
\polyline(3647,1552)(3657,1556)(3684,1566)(3704,1573)
\polyline(3761,1589)(3763,1589)(3789,1594)(3815,1599)(3820,1600)
\polyline(3880,1608)(3889,1609)(3912,1610)(3937,1610)(3940,1610)
\polyline(4000,1607)(4010,1607)(4034,1603)(4059,1599)
\polyline(4118,1587)(4137,1582)(4164,1574)(4175,1571)
\polyline(4232,1550)(4243,1546)(4268,1535)(4287,1526)
\polyline(4340,1499)(4343,1497)(4366,1484)(4388,1469)(4391,1467)
\polyline(4440,1432)(4450,1424)(4469,1408)(4485,1393)
\polyline(4527,1350)(4537,1340)(4553,1321)(4566,1304)
\polyline(4600,1255)(4612,1237)(4626,1214)(4631,1204)
\polyline(4659,1151)(4664,1139)(4675,1114)(4682,1095)
\polyline(4703,1039)(4704,1035)(4711,1009)(4718,982)(4718,981)
\polygon*(4709,944)(4739,824)(4769,944)
\polygon(4709,944)(4739,824)(4769,944)
}%
\end{picture}%
"#
    );
    let expected: &[&str] = &[];
    assert_eq!(msgs, expected);
    assert_eq!(exit, 0);
}

#[test]
fn arc_boxes_page_mode() {
    let body = r#"2 4 1 2 0 7 50 -1 15 4.000 0 0 7 0 0 5
	 3000 600 1800 600 1800 1500 3000 1500 3000 600
2 4 0 2 4 7 50 -1 35 0.000 0 0 9 0 0 5
	 600 2000 2400 2000 2400 2800 600 2800 600 2000
2 4 4 1 0 7 50 -1 -1 3.000 2 2 20 0 0 5
	 3000 2000 5400 2000 5400 3800 3000 3800 3000 2000
"#;
    let (out, msgs, exit) = run("pict2e", body, &[('P', None), ('v', None)]).unwrap();
    assert_eq!(
        out,
        r#"\documentclass{minimal}
\usepackage[papersize={4.028in,2.695in},margin=0pt]{geometry}
\usepackage{pict2e,graphics,color}
\parindent0pt
\begin{document}
\unitlength3947sp% 3946.9 sp = (1/1200) in
\begin{picture}(4834,3234)%(0,0)
%
% Fig POLYLINE object
%
% Fill
% open color scope
{\color[gray]{0.75}
\circlearc[1]{2317}{3107}{105}{0}{90}\circlearc{1327}{3107}{105}{90}{180}%
\circlearc{1327}{2417}{105}{180}{270}\circlearc{2317}{2417}{105}{270}{360}\closepath\fillpath
\color{black}
\linethickness{15\unitlength}%\thicklines
\polyline(1286,3205)(1278,3200)(1269,3195)(1261,3189)(1253,3181)(1245,3173)(1240,3167)
\polyline(1222,3111)(1222,3107)(1222,3051)
\multiput(1222,2991)(0,-120){5}{\line(0,-1){60}}
\polyline(1225,2391)(1226,2386)(1229,2376)(1234,2368)(1239,2359)(1245,2351)(1253,2343)(1255,2341)
\polyline(1307,2314)(1316,2312)(1327,2312)(1367,2312)
\multiput(1427,2312)(120,-0){7}{\line(1,0){60}}
\polyline(2267,2312)(2317,2312)(2327,2312)
\polyline(2382,2334)(2383,2335)(2391,2343)(2399,2351)(2405,2359)(2410,2368)(2415,2376)(2417,2382)
\multiput(2422,2442)(0,120){6}{\line(0,1){60}}
\polyline(2408,3159)(2405,3165)(2399,3173)(2391,3181)(2383,3189)(2375,3195)(2366,3200)(2366,3200)
\multiput(2308,3212)(-120,-0){8}{\line(-1,0){60}}
\polyline(1348,3212)(1327,3212)(1316,3212)(1305,3210)(1296,3208)(1289,3206)
%
% Fig POLYLINE object
%
% Fill
\color[gray]{1.75}
\circlearc[1]{157}{1677}{135}{180}{90}\circlearc{1687}{1677}{135}{90}{0}%
\circlearc{1687}{1147}{135}{0}{-90}\circlearc{157}{1147}{135}{-90}{-180}\closepath\fillpath
\color{red}
\put(922,1412){\oval[135](1800,800)}
%
% Fig POLYLINE object
%
\color{black}
\linethickness{7\unitlength}%\thinlines
\squarecap%
\beveljoin%
\polyline(4637,1790)(4651,1784)(4666,1776)(4677,1770)
\Line(4694,1759)(4705,1749)
\polyline(4717,1740)(4721,1737)(4728,1730)
\polyline(4742,1716)(4747,1711)(4758,1697)(4769,1684)(4771,1681)
\polyline(4781,1664)(4786,1656)(4789,1651)
\polyline(4795,1638)(4800,1627)(4801,1624)
\polyline(4808,1605)(4810,1598)(4814,1582)(4817,1565)(4818,1561)
\polyline(4820,1541)(4821,1530)(4821,1526)
\multiput(4822,1511)(0,-130){10}{\line(0,-1){15}}
\multiput(4822,1476)(0,-130){9}{\line(0,-1){45}}
\multiput(4822,1411)(0,-130){9}{\line(0,-1){15}}
\polyline(4822,306)(4821,294)(4820,276)(4817,261)
\Line(4814,242)(4810,227)
\polyline(4806,213)(4805,211)(4801,199)
\polyline(4793,181)(4786,168)(4778,154)(4770,142)
\Line(4757,126)(4748,114)
\polyline(4738,104)(4734,100)(4727,93)
\polyline(4712,80)(4707,76)(4694,65)(4680,56)(4676,54)
\polyline(4658,44)(4651,40)(4645,37)
\polyline(4631,32)(4623,29)(4617,27)
\polyline(4597,21)(4592,20)(4575,17)(4558,14)(4553,14)
\polyline(4533,13)(4522,12)(4518,12)
\multiput(4503,12)(-130,-0){14}{\line(-1,0){15}}
\multiput(4468,12)(-130,-0){14}{\line(-1,0){45}}
\multiput(4403,12)(-130,-0){13}{\line(-1,0){15}}
\polyline(2713,12)(2704,13)(2698,13)
\polyline(2683,14)(2669,17)(2668,17)
\polyline(2649,21)(2636,24)(2621,29)(2607,34)(2606,34)
\polyline(2588,43)(2578,48)(2575,50)
\polyline(2562,57)(2550,65)(2549,66)
\polyline(2534,79)(2523,87)(2510,100)(2501,109)
\polyline(2488,124)(2486,127)(2478,136)
\polyline(2470,148)(2466,154)(2462,161)
\polyline(2452,179)(2450,183)(2444,197)(2439,211)(2436,220)
\polyline(2431,240)(2430,242)(2428,254)
\polyline(2425,269)(2424,276)(2424,284)
\polyline(2422,304)(2422,312)(2422,349)
\multiput(2422,369)(0,130){9}{\line(0,1){15}}
\multiput(2422,399)(0,130){9}{\line(0,1){15}}
\multiput(2422,434)(0,130){8}{\line(0,1){45}}
\polyline(2422,1474)(2422,1512)(2422,1519)
\polyline(2423,1539)(2424,1548)(2425,1554)
\polyline(2428,1569)(2430,1582)(2430,1583)
\polyline(2436,1603)(2439,1613)(2444,1627)(2450,1641)(2452,1644)
\polyline(2461,1662)(2466,1670)(2469,1675)
\polyline(2478,1687)(2486,1697)(2487,1699)
\polyline(2500,1714)(2510,1724)(2523,1737)(2533,1745)
\polyline(2548,1758)(2550,1759)(2561,1766)
\polyline(2574,1774)(2578,1776)(2587,1781)
\polyline(2605,1789)(2607,1790)(2621,1795)(2636,1800)(2648,1803)
\polyline(2667,1807)(2669,1807)(2682,1809)
\polyline(2697,1811)(2704,1811)(2712,1811)
\multiput(2732,1812)(130,-0){14}{\line(1,0){45}}
\multiput(2797,1812)(130,-0){14}{\line(1,0){15}}
\multiput(2827,1812)(130,-0){13}{\line(1,0){15}}
\polyline(4517,1812)(4522,1812)(4532,1811)
\polyline(4552,1810)(4558,1810)(4575,1807)(4592,1804)(4596,1803)
\polyline(4616,1797)(4623,1795)(4630,1793)
}% close color scope, return to color of surrounding text
\buttcap%
\miterjoin%
\end{picture}%
\end{document}"#
    );
    let expected: &[&str] = &[];
    assert_eq!(msgs, expected);
    assert_eq!(exit, 0);
}

#[test]
fn options_and_messages() {
    let body = "2 1 0 1 0 7 50 -1 -1 0.000 0 0 -1 0 0 2\n\t 600 600 1800 900\n";
    let (_, msgs, _) = run("pict2e", body, &[('f', Some("nope"))]).unwrap();
    assert_eq!(msgs, ["warning: non-standard font name nope ignored"]);
    let err = run("pict2e", body, &[('q', Some("1"))]).unwrap_err();
    assert_eq!(err, "Argument -q unknown to pict2e driver.");
    // -G is accepted and ignored (fig2dev's test "ignore -G option").
    let (out, _, exit) = run("pict2e", body, &[('G', Some("0.2:1cm"))]).unwrap();
    assert_eq!(exit, 0);
    assert!(out.contains("\\Line(12,312)(1212,12)"), "{out}");
    let spline = "3 0 0 1 0 7 50 -1 -1 0.000 0 0 0 3\n\t 600 600 1200 1200 1800 600\n";
    let fig = format!("#FIG 3.1\nLandscape\nCenter\nInches\n1200 2\n{spline}");
    let (_, msgs, _) = tex_common::run_with("pict2e", fig.as_bytes(), None, &[], false).unwrap();
    assert!(
        msgs.contains(&"Can't generate spline; omitting object".to_string()),
        "{msgs:?}"
    );
}

#[test]
fn hostile_values_dont_panic() {
    // Huge coordinates and radii, tiny dash lengths, a degenerate arc box,
    // a huge ellipse angle, arcs ending at multiples of pi/4 (fig2dev's
    // tickets #145, #148), zero-height arc arrows (#74).
    let bodies = [
        "2 1 1 1 0 7 50 -1 -1 0.001 0 0 -1 1 1 2
	1 1 1.00 60.00 120.00
	1 1 1.00 60.00 120.00
	 0 0 2147483647 -2147483648
2 2 3 1 0 7 50 -1 -1 0.010 0 0 -1 0 0 5
	 -2147483648 0 2147483647 0 2147483647 9 0 9 0 0
2 4 1 1 0 7 50 -1 -1 4.0 0 0 0 0 0 5
	 0 0 0 0 0 0 0 0 0 0
1 1 1 1 0 7 50 -1 -1 4.0 1 1e300 0 0 5 5 0 0 0 0
",
        "5 1 2 4 7 2 0 -1 0 0 0 0 1 1 79E6 12003420 79196029 3765 5984 3270 6254 51752685
	1 1 2 120 240
	1 1 2 120 240
5 1 2 4 7 2 0 -1 0 0 0 0 1 1 7956 3420 6029 3765 5 84 3270 6254 2685
	1 1 2 120 240
	1 1 2 120 240
5 1 0 1 0 7 50 -1 -1 0.0 0 0 1 0 0.0 0.0 600 0 0 600 -600 0
	1 1 1.0 60.0 0.0
",
    ];
    for body in bodies {
        for opts in [&[][..], &[('r', None)][..], &[('m', Some("0"))][..]] {
            let _ = run("pict2e", body, opts);
        }
    }
}

/// Opt-in: `cargo test -p fig2dev-rs-lib --test pict2e -- --ignored --nocapture`.
#[test]
#[ignore]
fn same_as_fig2dev() {
    let extra: Vec<&str> = HAND.to_vec();
    let opts: &[&[&str]] = &[
        &[],
        &["-e", "-v"],
        &["-P", "-r", "-b", "20"],
        &["-R", "3", "-C", "4", "-T"],
    ];
    if let Some((same, total)) = compare_with_fig2dev("pict2e", &extra, opts) {
        assert!(same * 20 >= total * 19, "{same} of {total} identical");
    }
}
