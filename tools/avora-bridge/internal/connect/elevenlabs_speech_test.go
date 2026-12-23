package connect

import (
	"encoding/json"
	"reflect"
	"testing"
)

func TestSpeechBody(t *testing.T) {
	body, err := speechBody(Args{}, "Olá")
	if err != nil || body["model_id"] != elevenModel || len(body) != 2 {
		t.Fatal(body, err)
	}
	var args Args
	if err := json.Unmarshal([]byte(`{"model_id":"eleven_v3","speed":1.1,"style":0,"stability":0.5,"similarity_boost":1,"use_speaker_boost":false}`), &args); err != nil {
		t.Fatal(err)
	}
	body, err = speechBody(args, "Olá")
	delete(args, "model_id")
	if err != nil || body["model_id"] != "eleven_v3" || !reflect.DeepEqual(body["voice_settings"], map[string]any(args)) {
		t.Fatal(body, err)
	}
	for _, invalid := range []Args{{"speed": 1.3}, {"style": -0.1}, {"stability": "0.2"}, {"model_id": " "}, {"use_speaker_boost": 0.0}} {
		if _, err := speechBody(invalid, "Olá"); err == nil {
			t.Fatal(invalid)
		}
	}
}

func TestSpeechSchema(t *testing.T) {
	for _, tool := range (&ElevenLabs{}).Tools() {
		if tool.Name != "elevenlabs_falar" {
			continue
		}
		var schema struct{ Properties map[string]any }
		if err := json.Unmarshal([]byte(tool.Params), &schema); err != nil {
			t.Fatal(err)
		}
		for _, key := range []string{"texto", "voz", "arquivo", "model_id", "speed", "style", "similarity_boost", "stability", "use_speaker_boost"} {
			if schema.Properties[key] == nil {
				t.Fatal(key)
			}
		}
		return
	}
	t.Fatal("elevenlabs_falar ausente")
}
