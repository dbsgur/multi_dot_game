// 모든 사람이 같이 쓰는 몸 틀. 무기가 바뀌어도 같은 사람으로 보이게 얼굴과 비율은 여기서만 정한다.
// 글자마다 색을 정하는 것은 그리는 쪽이다. sprite(COAT.down, 색표)처럼 쓴다.

export const SKIN = { L: 'skin3', s: 'skin2', S: 'skin1', e: 'ink', c: 'rose' };

/** 얼굴 다섯 줄. h, H는 머리카락. 옆모습은 왼쪽을 본다. */
export const FACE = {
  down: [
    '..hLLLssssssSh..',
    '..hLLesssseSSh..',
    '..hLLesssseSSh..',
    '...LcsssssscS...',
    '....LssssSSS....',
  ],
  up: [
    '..hhhhhhhhhhhh..',
    '..HHhhhhhhhhhh..',
    '..HHhhhhhhhhhh..',
    '...Hhhhhhhhhh...',
    '....hhhhhhhh....',
  ],
  side: [
    '..LLsssShhhhhh..',
    '..LesssSHhhhhh..',
    '..LesssSHhhhhh..',
    '..scsssSShhhh...',
    '...sssSSS.......',
  ],
};

/**
 * 저고리 일곱 줄. 소매 A a q, 몸판 B b D, 깃 w W, 허리띠 R r d, 허리띠 아래 자락 F f V, 손 L s S.
 * swing은 화면 왼쪽 팔이 앞으로 나온 걸음이고, 반대쪽 걸음은 뒤집어 쓴다.
 */
export const COAT = {
  down: [
    '....BBwwWWbD....',
    '...ABbbwWbbDq...',
    '..AAbbbwWbbbqq..',
    '..AaDbbbWbbDaq..',
    '..AaDrRrrrdDaq..',
    '..LsDbbbrdbDsS..',
    '...FffffrfffV...',
  ],
  downSwing: [
    '....BBwwWWbD....',
    '...ABbbwWbbDq...',
    '..AAbbbwWbbbqq..',
    '..AaDbbbWbbDaq..',
    '..LsDrRrrrdDaq..',
    '....FfffrdffaV..',
    '...FffffrffVsS..',
  ],
  up: [
    '....BBbbbbbD....',
    '...ABbbbbbbDq...',
    '..AAbbbbbbbbqq..',
    '..AaDbbbbbbDaq..',
    '..AaDrRrrrdDaq..',
    '..LsDbbbbbbDsS..',
    '...FffffVfffV...',
  ],
  upSwing: [
    '....BBbbbbbD....',
    '...ABbbbbbbDq...',
    '..AAbbbbbbbbqq..',
    '..AaDbbbbbbDaq..',
    '..LsDrRrrrdDaq..',
    '....FfffffffaV..',
    '...FffffVffVsS..',
  ],
  side: [
    '.....BwbbbD.....',
    '.....BBbbbDD....',
    '....BBbAbbDD....',
    '....BbAaaqbD....',
    '....RrAaaqrd....',
    '....BbLsSbbD....',
    '....FffffffVV...',
  ],
  sideForward: [
    '.....BwbbbD.....',
    '.....BBbbbDD....',
    '....AABbbbDD....',
    '...AAaabDbbD....',
    '..LsarrrDrrd....',
    '...sBbbbbbbD....',
    '....FffffffVV...',
  ],
  sideBack: [
    '.....BwbbbD.....',
    '.....BBbbbDD....',
    '....BBbbAbbD....',
    '....BbbDAaaqq...',
    '....RrrrDaasS...',
    '....BbbbbDbS....',
    '....FffffffVV...',
  ],
};

/** 바닥까지 내려오는 두루마기 아홉 줄. 신발까지 들어 있다. 겉 P p q Q, 깃과 소매 끝 w W, 허리띠 T t i. */
export const ROBE = {
  down: [
    '....PwwwWWWq....',
    '...PPpwwWWqqQ...',
    '..PPpppwWppqQQ..',
    '..PpqppwWppQpQ..',
    '.PPpqtTtttiQpqQ.',
    '.wWWqpppppqQWWW.',
    '..LsPppppppqsS..',
    '...PpppqpppqQ...',
    '...kkK....kkK...',
  ],
  downSwing: [
    '....PwwwWWWq....',
    '...PPpwwWWqqQ...',
    '..PPpppwWppqQQ..',
    '.PPpqppwWppQpQ..',
    '.wWWqtTtttiQpqQ.',
    '..LsqpppppqQpqQ.',
    '...PPppppppqWWW.',
    '...PppppqppqQsS.',
    '...kkK..........',
  ],
  up: [
    '....PPppppqq....',
    '...PPppppppqQ...',
    '..PPppppppppQQ..',
    '..PpqppppppQpQ..',
    '.PPpqtTtttiQpqQ.',
    '.wWWqppppppQWWW.',
    '..LsPppppppqsS..',
    '...PpppqpppqQ...',
    '...kkK....kkK...',
  ],
  upSwing: [
    '....PPppppqq....',
    '...PPppppppqQ...',
    '..PPppppppppQQ..',
    '.PPpqppppppQpQ..',
    '.wWWqtTtttiQpqQ.',
    '..LsqppppppQpqQ.',
    '...PPppppppqWWW.',
    '...PppppqppqQsS.',
    '...kkK..........',
  ],
  side: [
    '.....PwpppqQ....',
    '....PPppppqQ....',
    '....PpPPppqqQ...',
    '...PPPPpppqqQ...',
    '...tTPppppqiQ...',
    '...PwWWpppqqQ...',
    '...PpLsppppqqQ..',
    '...PpppppppqqQ..',
    '....kkkK........',
  ],
  sideForward: [
    '.....PwpppqQ....',
    '....PPppppqQ....',
    '...PPPPpppqqQ...',
    '..PPPppppqqqQ...',
    '..wWWTttttqiQ...',
    '..LsPpppppqqQ...',
    '...PpppppppqqQ..',
    '..PppppppppqqQ..',
    '..kkk....KKK....',
  ],
  sideBack: [
    '.....PwpppqQ....',
    '....PPppppqQ....',
    '....PpppPPqqQ...',
    '...PppppPPPqQ...',
    '...tTtttiPPqQ...',
    '...PppppqwWWQ...',
    '...PpppppqLsqQ..',
    '..PppppppppqqQ..',
    '..KKk....kkk....',
  ],
};

/** 바지와 신발 두 줄. 바지 p P, 신발 k K. */
export const LEGS = {
  stand: ['....pPP..pPP....', '....kkK..kkK....'],
  stepLeft: ['....pPP..kkK....', '....kkK.........'],
  stepRight: ['....kkK..pPP....', '.........kkK....'],
  side: ['.....ppPP.......', '....kkkkK.......'],
  sideWide: ['....pp..PPP.....', '...kkk....KK....'],
  sideWideOther: ['....PP..ppp.....', '...KKk....kk....'],
  lunge: ['....pp...PPP....', '...kkk.....KK...'],
};
