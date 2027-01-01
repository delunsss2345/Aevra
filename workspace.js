const sampleWorkspace = (() => {
  const places = {
    Home: 'house',
    Desktop: 'monitor',
    Documents: 'file-text',
    Downloads: 'download',
    Pictures: 'image',
    Music: 'music',
  };
  const album = ['Lake.jpg', 'Coast.jpg', 'Tuscany.jpg', 'Moonlight.jpg'];
  const folders = {
    Projects: ['briefcase-business', 204, ['Plan.txt', 'Notes.txt']],
    Design: ['palette', 259, ['Palette.txt', album[3]]],
    Photos: ['camera', 37, album],
    Code: ['code-xml', 158, ['Readme.md']],
    Archive: ['archive', 345, ['Trip.txt', album[0]]],
  };
  const notes = {
    'Notes.txt':
      'Weekends away\n\nPack the camera, two rolls of film and a warm sweater.\nCatch the first train to the lake.',
    'Plan.txt':
      'Photo journal\n\nChoose a cover image.\nWrite a caption for each stop.\nPrint a small edition for friends.',
    'Palette.txt': 'Over the hills\n\nSky blue   #D3EAFF\nMeadow   #84BB69\nDeep ink   #13243A',
    'Readme.md':
      '# Aevra\n\nA sample workspace for exploring the web demo. Your own files stay on your device.',
    'Trip.txt': 'Saturday · 06:45\nTrain to Florence\n\nSunday · 09:30\nWalk through the hills',
    'Playlist.txt': 'To listen to on the train\n\n01   Early light\n02   Pine forest\n03   Home again',
  };
  const library = {
    Home: [...Object.keys(folders), ...album, 'Notes.txt'],
    Desktop: ['Projects', 'Design', 'Notes.txt'],
    Documents: ['Plan.txt', 'Trip.txt', 'Notes.txt', 'Readme.md'],
    Downloads: [album[0], album[2], 'Archive'],
    Pictures: album,
    Music: ['Playlist.txt'],
    'This PC': Object.keys(places),
    ...Object.fromEntries(Object.entries(folders).map(([name, info]) => [name, info[2]])),
  };
  return {places, album, folders, notes, library};
})();
