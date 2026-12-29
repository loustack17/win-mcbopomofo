// Copyright (c) 2026 and onwards The McBopomofo Authors.
//
// Permission is hereby granted, free of charge, to any person
// obtaining a copy of this software and associated documentation
// files (the "Software"), to deal in the Software without
// restriction, including without limitation the rights to use,
// copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the
// Software is furnished to do so, subject to the following
// conditions:
//
// The above copyright notice and this permission notice shall be
// included in all copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
// EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES
// OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
// NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT
// HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
// WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
// FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR
// OTHER DEALINGS IN THE SOFTWARE.
#include "Composition.h"

#include "Log.h"

namespace McBopomofo {

namespace {

constexpr McbKeyboardLayout ToRust(KeyboardLayout layout) {
  return static_cast<McbKeyboardLayout>(layout);
}

static_assert(ToRust(KeyboardLayout::Standard) == kMcbLayoutStandard);
static_assert(ToRust(KeyboardLayout::ETen) == kMcbLayoutETen);
static_assert(ToRust(KeyboardLayout::Hsu) == kMcbLayoutHsu);
static_assert(ToRust(KeyboardLayout::ETen26) == kMcbLayoutETen26);
static_assert(ToRust(KeyboardLayout::IBM) == kMcbLayoutIBM);
static_assert(ToRust(KeyboardLayout::HanyuPinyin) == kMcbLayoutHanyuPinyin);

std::string ToString(McbUtf8Slice text) { return {text.data, text.length}; }

McbCandidateReceiver AppendTo(std::vector<Composition::Candidate>& output) {
  return {[](void* context, McbUtf8Slice reading, McbUtf8Slice value,
             McbUtf8Slice rawValue) {
            static_cast<std::vector<Composition::Candidate>*>(context)
                ->emplace_back(ToString(reading), ToString(value),
                               ToString(rawValue));
          },
          &output};
}

}  // namespace

void Composition::Deleter::operator()(void* composition) const {
  mcb_composition_free(composition);
}

Composition::Composition(std::shared_ptr<McBopomofoLM> lm,
                         std::shared_ptr<VariantAnnotator> annotator)
    : lm_(std::move(lm)),
      annotator_(std::move(annotator)),
      composition_(mcb_composition_new()) {}

const void* Composition::annotator() const {
  return annotator_ != nullptr ? annotator_->handle() : nullptr;
}

void Composition::setKeyboardLayout(KeyboardLayout layout) {
  layout_ = layout;
  mcb_composition_set_layout(composition_.get(), ToRust(layout));
}

void Composition::setSelectsAfterCursor(bool selectsAfterCursor) {
  mcb_composition_set_selects_after_cursor(composition_.get(),
                                           selectsAfterCursor);
}

// std::filesystem::path::string() is in the ANSI code page on Windows, while
// Rust expects UTF-8.
void Composition::setUsagePath(const std::filesystem::path& path) {
  const auto utf8 = path.u8string();
  mcb_composition_set_usage_path(
      composition_.get(),
      {reinterpret_cast<const char*>(utf8.data()), utf8.size()});
}

bool Composition::acceptsKey(char key) const {
  return mcb_composition_accepts_key(composition_.get(), key);
}

bool Composition::pushKey(char key) {
  return mcb_composition_push_key(composition_.get(), key);
}

void Composition::backspaceReading() {
  mcb_composition_reading_backspace(composition_.get());
}

void Composition::clearReading() {
  mcb_composition_clear_reading(composition_.get());
}

McbReadingState Composition::readingState() const {
  return mcb_composition_reading_state(composition_.get());
}

bool Composition::isEmpty() const {
  return readingState().isEmpty && length() == 0;
}

size_t Composition::length() const {
  return mcb_composition_position(composition_.get()).length;
}

size_t Composition::cursor() const {
  return mcb_composition_position(composition_.get()).cursor;
}

size_t Composition::candidatePosition(size_t cursor) const {
  return mcb_composition_candidate_position(composition_.get(), cursor);
}

void Composition::clear() { mcb_composition_clear(composition_.get()); }

bool Composition::composeReading(bool applyMemory) {
  return mcb_composition_compose_reading(composition_.get(), lm_->dictionary(),
                                         applyMemory);
}

void Composition::insert(const std::string& reading) {
  mcb_composition_insert(composition_.get(), lm_->dictionary(),
                         ToSlice(reading));
}

void Composition::insertWithValue(const std::string& reading,
                                  const std::string& value) {
  mcb_composition_insert_with_value(composition_.get(), lm_->dictionary(),
                                    ToSlice(reading), ToSlice(value));
}

bool Composition::deleteReading(McbDeletion deletion) {
  return mcb_composition_delete(composition_.get(), lm_->dictionary(),
                                deletion);
}

void Composition::deleteCandidateReading() {
  mcb_composition_delete_candidate_reading(composition_.get(),
                                           lm_->dictionary());
}

void Composition::setCursor(size_t cursor) {
  mcb_composition_set_cursor(composition_.get(), cursor);
}

bool Composition::moveCursor(McbCursorMove movement) {
  return mcb_composition_move_cursor(composition_.get(), movement);
}

void Composition::stepBackToCandidates() {
  mcb_composition_step_back_to_candidates(composition_.get());
}

Composition::Text Composition::text() const {
  Text result;
  mcb_composition_text(
      composition_.get(), annotationEnabled_, annotator(),
      {[](void* context, McbComposedText composed) {
         auto* text = static_cast<Text*>(context);
         text->text = ToString(composed.text);
         text->cursor = composed.cursor;
         if (composed.readingBefore.length != 0) {
           text->betweenReadings.emplace(ToString(composed.readingBefore),
                                         ToString(composed.readingAfter));
         }
         if (composed.isAnnotated) {
           text->annotation = composed.annotation;
         }
       },
       &result});
  return result;
}

Composition::Marking Composition::marking(size_t begin) const {
  Marking result;
  mcb_composition_marking(
      composition_.get(), lm_->dictionary(), begin, annotationEnabled_,
      annotator(),
      {[](void* context, McbMarking marking) {
         *static_cast<Marking*>(context) = {ToString(marking.text),
                                            marking.cursor,
                                            ToString(marking.head),
                                            ToString(marking.marked),
                                            ToString(marking.tail),
                                            ToString(marking.reading),
                                            ToString(marking.spokenReading),
                                            marking.status,
                                            marking.readingLimit};
       },
       &result});
  return result;
}

std::string Composition::output(McbOutputForm form) const {
  std::string text;
  mcb_composition_output(composition_.get(), form, AppendTo(text));
  return text;
}

std::vector<Composition::Candidate> Composition::candidates(
    bool orderedByUsage) const {
  std::vector<Candidate> candidates;
  mcb_composition_candidates(composition_.get(), orderedByUsage,
                             AppendTo(candidates));
  return candidates;
}

void Composition::choose(const Candidate& candidate, size_t cursor,
                         bool movePastWord) {
  mcb_composition_choose(composition_.get(), ToSlice(candidate.reading),
                         ToSlice(candidate.value), cursor, movePastWord);
}

void Composition::recordSelection(const Candidate& candidate) {
  if (!mcb_composition_record_selection(
          composition_.get(), ToSlice(candidate.reading),
          ToSlice(candidate.value), ToSlice(candidate.rawValue))) {
    FCITX_MCBOPOMOFO_WARN() << "Failed to save candidate usage";
  }
}

bool Composition::cycleCandidate(bool backwards, bool orderedByUsage) {
  return mcb_composition_cycle_candidate(composition_.get(), backwards,
                                         orderedByUsage);
}

bool Composition::hasAlternativesBeforeCursor(
    const std::string& reading) const {
  return mcb_composition_has_alternatives_before_cursor(composition_.get(),
                                                        ToSlice(reading));
}

McbPrefixSearch Composition::findPrefixBeforeCursor(Prefix& prefix) const {
  return mcb_composition_prefix_before_cursor(
      composition_.get(), lm_->dictionary(),
      {[](void* context, size_t position, McbUtf8Slice reading,
          McbUtf8Slice value) {
         *static_cast<Prefix*>(context) = {position, ToString(reading),
                                           ToString(value)};
       },
       &prefix});
}

std::vector<Composition::Candidate> Composition::completions(
    const std::string& prefixReading, const std::string& prefixValue) const {
  std::vector<Candidate> candidates;
  mcb_completions(lm_->dictionary(), ToSlice(prefixReading),
                  ToSlice(prefixValue), AppendTo(candidates));
  return candidates;
}

std::vector<Composition::Candidate> Composition::completionEndings(
    const std::string& prefixReading, const std::string& prefixValue) const {
  std::vector<Candidate> candidates;
  mcb_completion_endings(lm_->dictionary(), ToSlice(prefixReading),
                         ToSlice(prefixValue), AppendTo(candidates));
  return candidates;
}

void Composition::insertCompletion(size_t position,
                                   const std::string& prefixReading,
                                   const std::string& prefixValue,
                                   const Candidate& completion) {
  mcb_composition_insert_completion(
      composition_.get(), lm_->dictionary(), position, ToSlice(prefixReading),
      ToSlice(prefixValue), ToSlice(completion.reading),
      ToSlice(completion.value));
}

}  // namespace McBopomofo
