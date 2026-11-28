use super::*;

#[test]
fn offline_audio_silence_depends_on_reachable_started_sources() {
    let mut vm = new_storage_test_vm("https://audio-graph-silence.test/");
    vm.exec(r#"
globalThis.__audioSilenceResults = [];
for (const mode of ['empty', 'unconnected', 'not-started', 'future', 'disconnected-source', 'disconnected-sink', 'cycle', 'connected', 'duplicate', 'selected-disconnect']) {
  const ctx = new OfflineAudioContext(1, 100, 44100);
  const osc = ctx.createOscillator(), comp = ctx.createDynamicsCompressor();
  if (mode !== 'empty' && mode !== 'unconnected') {
    osc.connect(comp);
    comp.connect(ctx.destination);
  }
  if (mode !== 'empty' && mode !== 'not-started') osc.start(mode === 'future' ? 1 : 0);
  if (mode === 'disconnected-source') osc.disconnect();
  if (mode === 'disconnected-sink') comp.disconnect(ctx.destination);
  if (mode === 'cycle') { osc.disconnect(); const a = ctx.createAnalyser(); comp.connect(a); a.connect(comp); }
  if (mode === 'duplicate') { osc.connect(comp); osc.connect(comp); }
  if (mode === 'selected-disconnect') { const a = ctx.createAnalyser(); osc.connect(a); osc.disconnect(a); }
  ctx.startRendering().then(buffer => {
    __audioSilenceResults.push([mode, buffer.getChannelData(0).some(x => x !== 0), comp.reduction < 0]);
  });
}
"#, None).expect("offline graph scenarios should render without hanging on a cycle");
    let result = vm.eval("JSON.stringify(__audioSilenceResults)").unwrap();
    assert_eq!(
        result,
        r#"[["empty",false,false],["unconnected",false,false],["not-started",false,false],["future",false,false],["disconnected-source",false,false],["disconnected-sink",false,false],["cycle",false,false],["connected",true,true],["duplicate",true,true],["selected-disconnect",true,true]]"#
    );
}

#[test]
fn offline_analyser_starts_silent_and_retains_the_rendered_input_snapshot() {
    let mut vm = new_storage_test_vm("https://audio-analyser-silence.test/");
    vm.exec(r#"
const ctx = new OfflineAudioContext(1, 5000, 44100);
const osc = ctx.createOscillator(), comp = ctx.createDynamicsCompressor();
const analyser = ctx.createAnalyser(), silent = ctx.createAnalyser();
const isSilent = node => { const data = new Float32Array(16); node.getFloatFrequencyData(data); return data.every(x => x === -Infinity); };
globalThis.__analyserSilence = [isSilent(analyser)];
osc.connect(comp); comp.connect(analyser); comp.connect(ctx.destination); osc.start();
__analyserSilence.push(isSilent(analyser));
ctx.oncomplete = () => {
  comp.disconnect(); osc.disconnect();
  __analyserSilence.push(isSilent(analyser), isSilent(silent));
};
ctx.startRendering();
"#, None).expect("analyser silence and retained rendering state should evaluate");
    assert_eq!(
        vm.eval("JSON.stringify(__analyserSilence)").unwrap(),
        "[true,true,false,true]"
    );
}
